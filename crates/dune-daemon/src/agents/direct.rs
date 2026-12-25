//! The spawner for tests and native development: no sandbox, no second user. Agents run as the
//! daemon's own user, under the same environment allowlist the launcher applies.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use dune_launcher::policy::{
    check_clone_url, check_env, check_import_path, check_name, check_session_id, project_dir,
};

use super::direct_run::{HolderPids, RunFailure, SOCKET, lent_env, run, start_holder};
use super::{HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner};

const COMMAND_LIMIT: Duration = Duration::from_secs(60);
const CLONE_LIMIT: Duration = Duration::from_secs(600);

/// Spawns `dune hold` directly. Project folders live under `projects_root`; sessions, scratch
/// dirs and engine accounts under `state_dir`.
#[derive(Clone, Debug)]
pub struct DirectSpawner {
    projects_root: PathBuf,
    state_dir: PathBuf,
    dune_bin: PathBuf,
    git: OsString,
    clone_limit: Duration,
    idle_ttl: Option<Duration>,
    pids: HolderPids,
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
        }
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
    async fn new_target(&self, name: &str) -> Result<PathBuf, SpawnError> {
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

    async fn create(&self, name: &str) -> Result<PathBuf, SpawnError> {
        let target = self.new_target(name).await?;
        let git = [
            self.git.as_os_str(),
            "init".as_ref(),
            "--quiet".as_ref(),
            "--".as_ref(),
            target.as_os_str(),
        ];

        run(&git, COMMAND_LIMIT)
            .await
            .map_err(|failure| failure.into_error("git init"))?;

        Ok(target)
    }

    async fn clone_repo(&self, name: &str, url: &str) -> Result<PathBuf, SpawnError> {
        check_clone_url(url).map_err(|error| SpawnError::BadRequest(error.0))?;

        let target = self.new_target(name).await?;
        let argv = [
            self.git.as_os_str(),
            "clone".as_ref(),
            "--quiet".as_ref(),
            "--".as_ref(),
            url.as_ref(),
            target.as_os_str(),
        ];

        match run(&argv, self.clone_limit).await {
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

    async fn spawn(&self, request: HolderRequest) -> Result<HolderHandle, SpawnError> {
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

        let root = self.projects_root.clone();

        blocking(move || project_dir(&root, &name)).await
    }

    async fn session_dir(&self, session: &str) -> Result<PathBuf, SpawnError> {
        private_dir(&self.state_dir.join("sessions").join(session)).await
    }

    async fn account_dir(&self, name: &str) -> Result<PathBuf, SpawnError> {
        check_name("account", name).map_err(|error| SpawnError::BadRequest(error.0))?;

        private_dir(&self.state_dir.join("accounts").join(name)).await
    }
}

/// Runs a policy check (it resolves symlinks on disk) off the async workers.
async fn blocking(
    check: impl FnOnce() -> Result<PathBuf, dune_launcher::policy::PolicyError> + Send + 'static,
) -> Result<PathBuf, SpawnError> {
    match tokio::task::spawn_blocking(check).await {
        Ok(checked) => checked.map_err(|error| SpawnError::BadRequest(error.0)),
        Err(error) => Err(SpawnError::Internal(format!("path check failed: {error}"))),
    }
}

async fn private_dir(path: &Path) -> Result<PathBuf, SpawnError> {
    tokio::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .await
        .map_err(|error| {
            SpawnError::Internal(format!("cannot make {}: {error}", path.display()))
        })?;

    Ok(path.to_owned())
}

impl Spawner for DirectSpawner {
    fn spawn_holder(&self, request: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        Box::pin(self.spawn(request))
    }

    fn create_project<'a>(&'a self, name: &'a str) -> SpawnFuture<'a, PathBuf> {
        Box::pin(self.create(name))
    }

    fn clone_project<'a>(&'a self, name: &'a str, url: &'a str) -> SpawnFuture<'a, PathBuf> {
        Box::pin(self.clone_repo(name, url))
    }

    fn import_project<'a>(&'a self, path: &'a Path) -> SpawnFuture<'a, PathBuf> {
        let (path, root) = (path.to_owned(), self.projects_root.clone());

        Box::pin(blocking(move || check_import_path(&path, &root)))
    }

    fn kill_holder<'a>(&'a self, session: &'a str) -> SpawnFuture<'a, ()> {
        Box::pin(async move {
            check_session_id(session).map_err(|error| SpawnError::BadRequest(error.0))?;

            match self.pids.get(session) {
                Some(pid) => dune_acp::process::kill_group(pid).map_err(|error| {
                    SpawnError::Internal(format!("cannot kill the holder: {error}"))
                }),
                None => Ok(()),
            }
        })
    }

    fn projects_root(&self) -> Option<&Path> {
        Some(&self.projects_root)
    }
}
