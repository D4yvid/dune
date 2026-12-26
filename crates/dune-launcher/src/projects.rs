//! Project folders: created and cloned as the agent user (root never writes in the projects
//! root), and imported after the path policy.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use crate::Context;
use crate::policy::{check_clone_url, check_import_path, check_name};
use crate::protocol::{ErrorCode, Reply};
use crate::sandbox::{SandboxSpec, sandbox_work_dir};
use crate::sandboxed::{Failure, GIT_BASE_ARGS, Output, repo_spec, run_command, run_sandboxed};
use crate::worktrees::{GitRun, LauncherGit, words};

const CREATE_TIMEOUT: Duration = Duration::from_secs(60);
const CLONE_TIMEOUT: Duration = Duration::from_secs(600);

/// The `PATH` of project commands (and of git's ssh): the system-wide profile only, never the
/// agent's own Nix profile, since these commands run outside the sandbox.
pub const PROJECT_PATH: &str = "/nix/var/nix/profiles/default/bin";

/// `setpriv` as the agent user, then `argv` under umask 022 (like the holder), so `dune` can
/// read the project. The launcher's own umask is 077 and an exec cannot change it without
/// `pre_exec`, hence the `sh` step; `sh` is the absolute path resolved at start.
pub fn agent_command(ctx: &Context, argv: &[OsString]) -> Vec<OsString> {
    let agent = ctx.agent.name.as_str();
    let mut command: Vec<OsString> = vec![
        ctx.setpriv.clone().into(),
        "--reuid".into(),
        agent.into(),
        "--regid".into(),
        agent.into(),
        "--clear-groups".into(),
        ctx.sh.clone().into(),
        "-c".into(),
        "umask 022 && exec \"$@\"".into(),
        "sh".into(),
    ];

    command.extend(argv.iter().cloned());

    command
}

/// The environment of the agent's project commands: no inherited variable, no password prompt.
pub fn agent_env(ctx: &Context) -> Vec<(OsString, OsString)> {
    vec![
        ("PATH".into(), PROJECT_PATH.into()),
        ("HOME".into(), ctx.agent_home.clone().into()),
        ("USER".into(), ctx.agent.name.clone().into()),
        ("GIT_TERMINAL_PROMPT".into(), "0".into()),
    ]
}

/// The message of a new project's first commit, which worktrees branch from.
const FIRST_COMMIT: &str = "chore: start the project";

/// The git steps that start a new project in its (empty) folder: `git init -b main`, then a first
/// empty commit, which worktrees branch from. Each runs through a [`GitRun`] from that folder.
pub fn start_steps() -> [Vec<OsString>; 2] {
    [
        words(&["init", "--quiet", "-b", "main"]),
        words(&["commit", "--quiet", "--allow-empty", "-m", FIRST_COMMIT]),
    ]
}

/// `mkdir` as the agent user, then `git init -b main` and a first empty commit inside the
/// project's sandbox. Any failure after the `mkdir` removes the folder: the name was free.
pub async fn create(ctx: &Context, name: &str) -> Reply {
    let target = match new_target(ctx, name) {
        Ok(target) => target,
        Err(reply) => return reply,
    };

    let mkdir = [OsString::from("mkdir"), "--".into(), target.clone().into()];

    if let Err(failure) = run_as_agent(ctx, &mkdir, CREATE_TIMEOUT).await {
        return exists_or_failed(&target, failure.message);
    }

    let run = LauncherGit::fresh(ctx, name, target.clone());
    for step in start_steps() {
        if let Err(failure) = run
            .git(step, Vec::new(), CREATE_TIMEOUT)
            .await
            .and_then(Output::check)
        {
            remove(ctx, &target).await;

            return failure.reply("git init");
        }
    }

    Reply::Project { path: target }
}

/// The protocols a clone may use, whatever the URL rewrites to: no `file`, `ext` or `git`.
pub const CLONE_PROTOCOLS: &str = "https:ssh";

/// CA bundle variables the clone takes from the launcher, and where their files may be: paths the
/// sandbox binds read-only.
pub(crate) const CA_VARS: [&str; 3] = ["NIX_SSL_CERT_FILE", "SSL_CERT_FILE", "GIT_SSL_CAINFO"];
const CA_ROOTS: [&str; 3] = ["/etc/ssl", "/nix/store", "/nix/var/nix/profiles"];

/// `git clone` of `url` into `<root>/<name>`, for up to ten minutes.
pub async fn clone(ctx: &Context, name: &str, url: &str) -> Reply {
    clone_with_limit(ctx, name, url, CLONE_TIMEOUT).await
}

/// The sandbox of the clone into `<root>/<name>`: that folder only, no account, https and ssh
/// only, and the CA bundle variables of the launcher (`inherited`) that name a file it shows.
pub fn clone_spec(
    ctx: &Context,
    name: &str,
    inherited: impl Fn(&str) -> Option<OsString>,
) -> SandboxSpec {
    let mut spec = repo_spec(ctx, ctx.projects_root.join(name), name, None);

    spec.setenv
        .push(("GIT_ALLOW_PROTOCOL".to_owned(), CLONE_PROTOCOLS.into()));

    spec.setenv.extend(ca_setenv(inherited));

    spec
}

/// The CA bundle variables of the launcher (`inherited`) that name a file the sandbox shows,
/// as sandbox variables.
pub(crate) fn ca_setenv(inherited: impl Fn(&str) -> Option<OsString>) -> Vec<(String, OsString)> {
    CA_VARS
        .iter()
        .filter_map(|var| {
            let value = inherited(var).filter(|value| visible_ca(Path::new(value)))?;

            Some(((*var).to_owned(), value))
        })
        .collect()
}

/// An absolute path without `..` under one of [`CA_ROOTS`].
pub(crate) fn visible_ca(path: &Path) -> bool {
    let clean = path
        .components()
        .all(|part| matches!(part, Component::RootDir | Component::Normal(_)));

    clean && path.is_absolute() && CA_ROOTS.iter().any(|root| path.starts_with(root))
}

/// `git <GIT_BASE_ARGS> clone --quiet -- <url> /work/<name>`, inside [`clone_spec`].
pub fn clone_argv(ctx: &Context, name: &str, url: &str) -> Vec<OsString> {
    let mut argv: Vec<OsString> = vec![ctx.git.clone().into()];

    argv.extend(GIT_BASE_ARGS.map(OsString::from));
    argv.extend(["clone", "--quiet", "--"].map(OsString::from));
    argv.push(url.into());
    argv.push(sandbox_work_dir(Some(name)).into());

    argv
}

/// The agent makes the empty folder, then clones into it inside the sandbox, which shows that
/// folder only. Any failure removes the folder: the name was free before.
pub async fn clone_with_limit(ctx: &Context, name: &str, url: &str, limit: Duration) -> Reply {
    if let Err(error) = check_clone_url(url) {
        return Reply::bad_request(error.0);
    }

    let target = match new_target(ctx, name) {
        Ok(target) => target,
        Err(reply) => return reply,
    };

    let mkdir = [OsString::from("mkdir"), "--".into(), target.clone().into()];

    if let Err(failure) = run_as_agent(ctx, &mkdir, CREATE_TIMEOUT).await {
        return exists_or_failed(&target, format!("git clone failed: {}", failure.message));
    }

    let cloned = run_sandboxed(
        ctx,
        &clone_spec(ctx, name, |var: &str| std::env::var_os(var)),
        &clone_argv(ctx, name, url),
        limit,
    )
    .await
    .and_then(Output::check);

    match cloned {
        Ok(_) => Reply::Project { path: target },
        Err(failure) => {
            remove(ctx, &target).await;

            failure.reply("git clone")
        }
    }
}

/// `rm -rf` as the agent, which made the folder.
async fn remove(ctx: &Context, target: &Path) {
    let remove = [
        OsString::from("rm"),
        "-rf".into(),
        "--".into(),
        target.into(),
    ];

    if let Err(failure) = run_as_agent(ctx, &remove, CREATE_TIMEOUT).await {
        tracing::warn!(target = %target.display(), error = %failure.message, "cannot remove a failed project folder");
    }
}

/// An existing folder directly inside the projects root.
pub fn import(ctx: &Context, path: &Path) -> Reply {
    match check_import_path(path, &ctx.projects_root) {
        Ok(path) => Reply::Project { path },
        Err(error) => Reply::bad_request(error.0),
    }
}

/// `<root>/<name>` for a valid name that is not taken (not even by a dangling symlink).
fn new_target(ctx: &Context, name: &str) -> Result<PathBuf, Reply> {
    check_name("project", name).map_err(|error| Reply::bad_request(error.0))?;

    let target = ctx.projects_root.join(name);

    if target.symlink_metadata().is_ok() {
        return Err(conflict(&target));
    }

    Ok(target)
}

fn conflict(target: &Path) -> Reply {
    Reply::error(
        ErrorCode::Conflict,
        format!("{} already exists", target.display()),
    )
}

/// A failure that left the folder in place was a race with another create: a conflict.
fn exists_or_failed(target: &Path, message: String) -> Reply {
    if target.symlink_metadata().is_ok() {
        return conflict(target);
    }

    Reply::failed(message)
}

/// Runs `argv` as the agent user, outside the sandbox, in its own process group, killing the
/// group after `limit`. A non-zero status is a failure.
async fn run_as_agent(ctx: &Context, argv: &[OsString], limit: Duration) -> Result<(), Failure> {
    run_command(ctx, &agent_command(ctx, argv), limit)
        .await
        .and_then(Output::check)
        .map(drop)
}
