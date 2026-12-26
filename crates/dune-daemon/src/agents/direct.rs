//! The spawner for tests and native development: no sandbox, no second user. Agents run as the
//! daemon's own user, under the same environment allowlist the launcher applies.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::Duration;

use dune_launcher::engines::DEFAULT_NIXPKGS;
use dune_launcher::policy::{
    check_clone_url, check_env, check_name, check_session_id, project_dir, worktree_dir,
};
use dune_launcher::projects::CLONE_PROTOCOLS;
use dune_launcher::sandboxed::GIT_BASE_ARGS;
use dune_launcher::worktrees::{GIT_ENV, GIT_LIMIT};

use super::direct_fs::{blocking, private_dir};
use super::direct_run::{READY_LIMIT, RunFailure, SOCKET, lent_env, run, start_holder};
use super::holder_pids::HolderPids;
use super::{HolderHandle, HolderRequest, SpawnError};

pub(super) const COMMAND_LIMIT: Duration = Duration::from_secs(60);
/// A spawn: the worktree preparation (a git command) and the holder's readiness.
pub(super) const SPAWN_LIMIT: Duration =
    Duration::from_secs(COMMAND_LIMIT.as_secs() + READY_LIMIT.as_secs());
/// A delete: up to six git steps (each under the launcher's git limit), the folder removal and
/// a margin.
pub(super) const DELETE_LIMIT: Duration =
    Duration::from_secs(GIT_LIMIT.as_secs() * 6 + COMMAND_LIMIT.as_secs() + 60);
const CLONE_LIMIT: Duration = Duration::from_secs(600);

/// Spawns `dune hold` directly. Project folders live under `projects_root`; sessions, scratch
/// dirs and engine accounts under `state_dir`.
#[derive(Clone, Debug)]
pub struct DirectSpawner {
    pub(super) projects_root: PathBuf,
    pub(super) state_dir: PathBuf,
    pub(super) dune_bin: PathBuf,
    pub(super) git: OsString,
    pub(super) clone_limit: Duration,
    pub(super) idle_ttl: Option<Duration>,
    pub(super) pids: HolderPids,
    /// The `nix` of package set builds, and the nixpkgs they use.
    pub(super) nix: OsString,
    pub(super) nixpkgs: String,
}

impl DirectSpawner {
    pub fn new(projects_root: PathBuf, state_dir: PathBuf, dune_bin: PathBuf) -> Self {
        tracing::warn!(
            "agents run as the daemon's own user without a sandbox (--unsandboxed-agents); \
             use this for development and tests only"
        );

        Self {
            projects_root,
            state_dir,
            dune_bin,
            git: "git".into(),
            clone_limit: CLONE_LIMIT,
            idle_ttl: None,
            pids: HolderPids::default(),
            nix: "nix".into(),
            nixpkgs: DEFAULT_NIXPKGS.to_owned(),
        }
    }

    /// Builds package sets with `program` (a name or a path) instead of `nix`; for tests.
    #[must_use]
    pub fn with_nix(mut self, program: impl Into<OsString>) -> Self {
        self.nix = program.into();

        self
    }

    /// Builds package sets from the nixpkgs `pin` (`ServiceConfig::nixpkgs`).
    #[must_use]
    pub fn with_nixpkgs(mut self, pin: impl Into<String>) -> Self {
        self.nixpkgs = pin.into();

        self
    }

    /// Runs `git` (a program name or path) and gives a clone `clone_limit`; for tests.
    #[must_use]
    pub fn with_git(mut self, git: impl Into<OsString>, clone_limit: Duration) -> Self {
        self.git = git.into();
        self.clone_limit = clone_limit;

        self
    }

    /// Holders stop after `ttl` without a client, unless a request sets its own; for tests.
    #[must_use]
    pub fn with_idle_ttl(mut self, ttl: Duration) -> Self {
        self.idle_ttl = Some(ttl);

        self
    }

    /// `<root>/<name>` for a valid name that is not taken (not even by a dangling symlink).
    pub(super) async fn new_target(&self, name: &str) -> Result<PathBuf, SpawnError> {
        check_name("project", name).map_err(|error| SpawnError::BadRequest(error.0))?;
        tokio::fs::create_dir_all(&self.projects_root)
            .await
            .map_err(|error| {
                SpawnError::Internal(format!("cannot make the projects root: {error}"))
            })?;

        let target = self.projects_root.join(name);

        if tokio::fs::symlink_metadata(&target).await.is_ok() {
            return Err(SpawnError::Conflict(format!(
                "{} already exists",
                target.display()
            )));
        }

        Ok(target)
    }

    pub(super) async fn clone_repo(&self, name: &str, url: &str) -> Result<PathBuf, SpawnError> {
        check_clone_url(url).map_err(|error| SpawnError::BadRequest(error.0))?;

        let target = self.new_target(name).await?;
        // The same guard as every other git dune runs on a project, and https or ssh only,
        // whatever the URL rewrites to.
        let mut argv = vec![self.git.as_os_str()];

        argv.extend(GIT_BASE_ARGS.iter().map(OsStr::new));
        argv.extend(["clone", "--quiet", "--"].map(OsStr::new));
        argv.extend([OsStr::new(url), target.as_os_str()]);

        let mut env = GIT_ENV.to_vec();

        env.push(("GIT_ALLOW_PROTOCOL", CLONE_PROTOCOLS));

        match run(&argv, &env, self.clone_limit).await {
            Ok(()) => Ok(target),
            Err(failure) => {
                if matches!(failure, RunFailure::TimedOut(_)) {
                    // A killed clone leaves a partial folder; the name was free before it.
                    let _ = tokio::fs::remove_dir_all(&target).await;
                }

                Err(failure.into_error("git clone"))
            }
        }
    }

    pub(super) async fn spawn(&self, request: HolderRequest) -> Result<HolderHandle, SpawnError> {
        let bad = |error: dune_launcher::policy::PolicyError| SpawnError::BadRequest(error.0);

        check_session_id(&request.session).map_err(bad)?;
        check_env(&request.env).map_err(bad)?;

        let (program, args) = request
            .engine_argv
            .split_first()
            .ok_or_else(|| SpawnError::BadRequest("engine_argv is empty".to_owned()))?;

        let cwd = self.work_dir(&request).await?;
        let session_dir = self.session_dir(&request.session).await?;
        let socket = session_dir.join(SOCKET);

        if tokio::net::UnixStream::connect(&socket).await.is_ok() {
            return Err(SpawnError::Conflict(format!(
                "a holder already runs for session {}",
                request.session
            )));
        }

        let mut env = lent_env();

        self.put_env_on_path(&mut env, &request);

        if let Some(var) = request.engine_kind.account_var()
            && let Some(account) = &request.account
        {
            env.push((var.into(), self.account_dir(account).await?.into()));
        }

        if let Some(ttl) = self.idle_ttl {
            env.push((
                "DUNE_HOLD_IDLE_TTL".into(),
                ttl.as_secs().to_string().into(),
            ));
        }

        env.extend(
            request
                .env
                .iter()
                .map(|(key, value)| (key.into(), value.into())),
        );

        let program = if program == "dune" {
            self.dune_bin.clone()
        } else {
            PathBuf::from(program)
        };

        let argv = self.holder_argv(&request.session, &session_dir, &cwd, &program, args);

        let held = (request.session.as_str(), &self.pids);
        let socket = start_holder(&argv, env, &session_dir, held).await?;

        Ok(HolderHandle { socket, cwd })
    }

    fn holder_argv(
        &self,
        session: &str,
        dir: &Path,
        cwd: &Path,
        program: &Path,
        args: &[String],
    ) -> Vec<OsString> {
        let mut argv: Vec<OsString> = vec![
            self.dune_bin.clone().into(),
            "hold".into(),
            "--session".into(),
            session.into(),
            "--dir".into(),
            dir.into(),
            "--cwd".into(),
            cwd.into(),
            // The daemon's own uid: the holder serves nobody else.
            "--client-uid".into(),
            rustix::process::getuid().as_raw().to_string().into(),
            "--".into(),
            program.into(),
        ];

        argv.extend(args.iter().map(OsString::from));

        argv
    }

    async fn work_dir(&self, request: &HolderRequest) -> Result<PathBuf, SpawnError> {
        let Some(name) = request.project.clone() else {
            return private_dir(&self.state_dir.join("scratch").join(&request.session)).await;
        };

        let (root, session) = (self.projects_root.clone(), request.session.clone());

        if request.worktree {
            return blocking(move || worktree_dir(&root, &name, &session)).await;
        }

        blocking(move || project_dir(&root, &name)).await
    }

    pub(super) async fn kill(&self, session: &str) -> Result<(), SpawnError> {
        check_session_id(session).map_err(|error| SpawnError::BadRequest(error.0))?;

        self.pids
            .kill(session)
            .map(|_| ())
            .map_err(|error| SpawnError::Internal(format!("cannot kill the holder: {error}")))
    }

    async fn session_dir(&self, session: &str) -> Result<PathBuf, SpawnError> {
        private_dir(&self.state_dir.join("sessions").join(session)).await
    }

    async fn account_dir(&self, name: &str) -> Result<PathBuf, SpawnError> {
        check_name("account", name).map_err(|error| SpawnError::BadRequest(error.0))?;

        private_dir(&self.state_dir.join("accounts").join(name)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_delete_limit_covers_its_worst_case() {
        // Six git steps at the launcher's git limit, and the folder removal.
        assert!(DELETE_LIMIT >= GIT_LIMIT * 6 + COMMAND_LIMIT);
    }
}
