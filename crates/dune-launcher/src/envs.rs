//! Project package sets: a project's `.dune/packages.nix` is built through Nix in the project's
//! sandbox, and a link in a folder only root can write names the result. Each new session reads
//! that link for the `bin` folder that goes first on its `PATH`.
//!
//! The file evaluates to a function `{ pkgs }: <derivation>`, normally
//! `pkgs.buildEnv { name = "dune-project-env"; paths = with pkgs; [ … ]; }`; `pkgs` is dune's
//! pinned nixpkgs.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::Context;
use crate::engines::cap_message;
use crate::holder::spec::git_dir;
use crate::policy::{PolicyError, project_dir, worktree_dir};
use crate::projects::ca_setenv;
use crate::protocol::Reply;
use crate::sandbox::{SandboxSpec, WorkDir};
use crate::sandboxed::{Output, repo_spec, run_sandboxed};

/// Where the links live: under `gcroots`, so each one keeps its environment from the garbage
/// collector. Only root can write there, so the agent cannot swap a link or a parent.
pub const ENVS_DIR: &str = "/nix/var/nix/gcroots/dune/envs";

/// The longest one `nix build` runs.
pub const BUILD_LIMIT: Duration = Duration::from_secs(30 * 60);

/// The package set, relative to the work dir.
pub const PACKAGES_FILE: &str = ".dune/packages.nix";

/// What the sandbox's nix needs and `/etc/nix` would otherwise give it: `nix build` and
/// `builtins.getFlake`.
pub const NIX_CONFIG: &str = "experimental-features = nix-command flakes";

const STORE_PREFIX: &str = "/nix/store/";

/// `nix build --no-link --print-out-paths --impure --expr '<expression>'` for the package set in
/// `work`. `nixpkgs` has passed `check_nixpkgs`, so it cannot break out of the string.
pub fn build_argv(nix: &Path, nixpkgs: &str, work: &Path) -> Vec<OsString> {
    let expression = format!(
        "let pkgs = (builtins.getFlake \"{nixpkgs}\").legacyPackages.${{builtins.currentSystem}}; \
         in import {}/{PACKAGES_FILE} {{ inherit pkgs; }}",
        work.display()
    );

    vec![
        nix.into(),
        "build".into(),
        "--no-link".into(),
        "--print-out-paths".into(),
        "--impure".into(),
        "--expr".into(),
        expression.into(),
    ]
}

/// `^/nix/store/[0-9a-z]{32}-[^/\s]+$`: one store path, and nothing a link could be turned
/// against.
pub fn check_store_path(path: &str) -> Result<(), PolicyError> {
    let rest = path.strip_prefix(STORE_PREFIX).unwrap_or_default();
    let hash = rest.get(..32).unwrap_or_default();
    let name = rest.get(32..).and_then(|tail| tail.strip_prefix('-'));
    let valid = hash.len() == 32
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte.is_ascii_lowercase())
        && name.is_some_and(|name| {
            !name.is_empty() && !name.contains('/') && !name.contains(char::is_whitespace)
        });

    if !valid {
        return Err(PolicyError(format!("{path:?} is not a Nix store path")));
    }

    Ok(())
}

/// The name of the link of `project`, or of its worktree session `session`.
pub fn link_name(project: &str, session: Option<&str>) -> String {
    match session {
        Some(session) => format!("{project}@{session}"),
        None => project.to_owned(),
    }
}

/// Points `<dir>/<link_name>` at `target`: a temporary link, then a `rename`, so a reader sees
/// the old target or the new one. `dir` must be a folder only root can write.
pub fn link_env(dir: &Path, link_name: &str, target: &Path) -> io::Result<()> {
    static TEMPS: AtomicU64 = AtomicU64::new(0);

    if link_name.is_empty() || link_name.starts_with('.') || link_name.contains('/') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("bad env link name {link_name:?}"),
        ));
    }

    let temp = dir.join(format!(
        ".{link_name}.{}.{}.tmp",
        std::process::id(),
        TEMPS.fetch_add(1, Ordering::Relaxed)
    ));

    std::os::unix::fs::symlink(target, &temp)?;

    std::fs::rename(&temp, dir.join(link_name)).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

/// The store path the link `name` in `dir` names, when it is one.
fn linked(dir: &Path, name: &str) -> Option<PathBuf> {
    let target = std::fs::read_link(dir.join(name)).ok()?;

    if check_store_path(target.to_str()?).is_err() {
        tracing::warn!(
            link = name,
            "an env link does not name a store path: ignored"
        );

        return None;
    }

    Some(target)
}

/// The environment of a session of `project`: its own (`session` is a worktree session) when it
/// has one, else the project's. A link that is not a store path is no environment.
pub fn session_env(dir: &Path, project: &str, session: Option<&str>) -> Option<PathBuf> {
    session
        .and_then(|session| linked(dir, &link_name(project, Some(session))))
        .or_else(|| linked(dir, &link_name(project, None)))
}

/// Removes the link of `project`'s session `session` (or the project's); a missing one is fine.
pub fn remove_link(dir: &Path, project: &str, session: Option<&str>) -> io::Result<()> {
    match std::fs::remove_file(dir.join(link_name(project, session))) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Removes every link of `project`: `<project>` and each `<project>@*`.
pub fn remove_project_links(dir: &Path, project: &str) -> io::Result<()> {
    let sessions = format!("{project}@");
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };

    for entry in entries {
        let name = entry?.file_name();
        let name = name.to_string_lossy();

        if name == project || name.starts_with(&sessions) {
            remove_link(dir, &name, None)?;
        }
    }

    Ok(())
}

/// The folder `nix build` works in, on the host: the project's, or the worktree of `session`.
/// The package set must be there (as a plain file: a link is no package set).
pub fn packages_dir(
    root: &Path,
    project: &str,
    session: Option<&str>,
) -> Result<PathBuf, PolicyError> {
    let work = match session {
        None => project_dir(root, project)?,
        Some(session) => worktree_dir(root, project, session)?,
    };

    if !std::fs::symlink_metadata(work.join(PACKAGES_FILE)).is_ok_and(|meta| meta.is_file()) {
        return Err(PolicyError(format!("{project} has no {PACKAGES_FILE}")));
    }

    Ok(work)
}

/// The sandbox `nix build` runs in: the project's folder, or the session's worktree.
fn build_spec(
    ctx: &Context,
    project: &str,
    session: Option<&str>,
) -> Result<SandboxSpec, PolicyError> {
    let source = packages_dir(&ctx.projects_root, project, session)?;
    let mut spec = match session {
        None => repo_spec(ctx, source, project, None),
        Some(session) => {
            let work = WorkDir::Worktree {
                git_dir: git_dir(&project_dir(&ctx.projects_root, project)?)?,
                source: source.clone(),
                name: project.to_owned(),
                session: session.to_owned(),
            };

            SandboxSpec {
                work,
                ..repo_spec(ctx, source, project, None)
            }
        }
    };

    spec.setenv
        .push(("NIXPKGS_ALLOW_UNFREE".into(), "1".into()));
    spec.setenv.push(("NIX_CONFIG".into(), NIX_CONFIG.into()));
    spec.setenv.extend(ca_setenv(|var| std::env::var_os(var)));

    Ok(spec)
}

/// Builds the package set of `project` (or of its worktree session `session`) and links the
/// result. A failure message is capped to fit the reply.
pub async fn build_env(ctx: &Context, project: &str, session: Option<&str>) -> Reply {
    match build(ctx, project, session).await {
        Ok(path) => Reply::Env { path },
        Err(Reply::Error { error, message }) => Reply::error(error, cap_message(&message)),
        Err(reply) => reply,
    }
}

async fn build(ctx: &Context, project: &str, session: Option<&str>) -> Result<PathBuf, Reply> {
    let spec = build_spec(ctx, project, session).map_err(|error| Reply::bad_request(error.0))?;
    let argv = build_argv(&ctx.nix, &ctx.nixpkgs, &spec.work_dir());
    let output = run_sandboxed(ctx, &spec, &argv, BUILD_LIMIT)
        .await
        .and_then(Output::check)
        .map_err(|failure| failure.reply("nix build"))?;
    let path = output.stdout.lines().last().unwrap_or_default().trim_end();

    check_store_path(path)
        .map_err(|_| Reply::failed(format!("nix build printed no store path, but {path:?}")))?;

    let target = PathBuf::from(path);
    let (dir, name, linked) = (
        ctx.envs_dir.clone(),
        link_name(project, session),
        target.clone(),
    );

    tokio::task::spawn_blocking(move || link_env(&dir, &name, &linked))
        .await
        .map_err(io::Error::other)
        .and_then(|linked| linked)
        .map_err(|error| Reply::failed(format!("cannot link the environment: {error}")))?;

    Ok(target)
}
