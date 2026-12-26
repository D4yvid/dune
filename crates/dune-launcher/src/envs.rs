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
pub const NIX_CONFIG: &str = "extra-experimental-features = nix-command flakes";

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

mod links;

pub use links::{link_env, link_name, remove_env, remove_link, session_env};

/// The only characters a work path may have: it goes into a Nix path literal unquoted. Paths
/// the launcher makes (`/work/<name>`) always pass; the direct spawner's host paths may not.
pub fn check_work_path(path: &Path) -> Result<(), PolicyError> {
    let text = path.to_string_lossy();
    let valid = text.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'+' | b'/' | b'-')
    }) && !text.contains('\u{fffd}');

    if !valid {
        return Err(PolicyError(format!(
            "cannot build in {text:?}: a path to a package set may only have the characters \
             A-Za-z0-9._+/-"
        )));
    }

    Ok(())
}

/// The store path `nix build --print-out-paths` printed in `stdout`: exactly one line is a store
/// path, and it is the last. Several outputs are refused, since one link names one environment.
pub fn built_path(stdout: &str) -> Result<&str, String> {
    let last = stdout.lines().last().unwrap_or_default().trim_end();
    let paths = stdout
        .lines()
        .filter(|line| check_store_path(line.trim_end()).is_ok())
        .count();

    match paths {
        1 if check_store_path(last).is_ok() => Ok(last),
        2.. => Err(
            "nix build printed several store paths: the package set must have one output; \
             use pkgs.buildEnv"
                .to_owned(),
        ),
        _ => Err(format!("nix build printed no store path, but {last:?}")),
    }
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
    inherited: impl Fn(&str) -> Option<OsString>,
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
    // /nix/store is read-only in the sandbox: nix must use the daemon (its socket is bound),
    // never a local store, which would need to lock paths in the store.
    spec.setenv.push(("NIX_REMOTE".into(), "daemon".into()));
    spec.setenv.extend(ca_setenv(inherited));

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
    let spec = build_spec(ctx, project, session, |var| std::env::var_os(var))
        .map_err(|error| Reply::bad_request(error.0))?;
    let argv = build_argv(&ctx.nix, &ctx.nixpkgs, &spec.work_dir());
    let output = run_sandboxed(ctx, &spec, &argv, BUILD_LIMIT)
        .await
        .and_then(Output::check)
        .map_err(|failure| failure.reply("nix build"))?;
    let path = built_path(&output.stdout).map_err(Reply::failed)?;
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

/// What the tests of the sandbox command line need.
#[cfg(feature = "test-support")]
pub mod test_support {
    use std::ffi::OsString;

    use super::{Context, PolicyError, SandboxSpec};

    /// [`super::build_spec`], with the launcher's variables given by `inherited`.
    pub fn build_spec(
        ctx: &Context,
        project: &str,
        session: Option<&str>,
        inherited: impl Fn(&str) -> Option<OsString>,
    ) -> Result<SandboxSpec, PolicyError> {
        super::build_spec(ctx, project, session, inherited)
    }
}
