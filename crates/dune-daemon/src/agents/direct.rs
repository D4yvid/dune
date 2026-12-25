//! The spawner for tests and native development: no sandbox, no second user. Agents run as the
//! daemon's own user, under the same environment allowlist the launcher applies.

use std::ffi::{OsStr, OsString};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use dune_launcher::policy::{
    check_clone_url, check_env, check_import_path, check_name, check_session_id, project_dir,
};

use super::direct_run::{RunFailure, SOCKET, lent_env, run, start_holder};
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
        }
    }

    /// `<root>/<name>` for a valid name that is not taken (not even by a dangling symlink).
    fn new_target(&self, name: &str) -> Result<PathBuf, SpawnError> {
        check_name("project", name).map_err(|error| SpawnError::BadRequest(error.0))?;
        std::fs::create_dir_all(&self.projects_root).map_err(|error| {
            SpawnError::Internal(format!("cannot make the projects root: {error}"))
        })?;

        let target = self.projects_root.join(name);

        if target.symlink_metadata().is_ok() {
            return Err(SpawnError::Conflict(format!(
                "{} already exists",
                target.display()
            )));
        }

        Ok(target)
    }

    async fn create(&self, name: &str) -> Result<PathBuf, SpawnError> {
        let target = self.new_target(name)?;
        let git = [
            OsStr::new("git"),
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

        let target = self.new_target(name)?;
        let argv = [
            OsStr::new("git"),
            "clone".as_ref(),
            "--quiet".as_ref(),
            "--".as_ref(),
            url.as_ref(),
            target.as_os_str(),
        ];

        match run(&argv, CLONE_LIMIT).await {
            Ok(()) => Ok(target),
            Err(failure) => {
                if matches!(failure, RunFailure::TimedOut(_)) {
                    // A killed clone leaves a partial folder; the name was free before it.
                    let _ = std::fs::remove_dir_all(&target);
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

        let cwd = self.work_dir(&request)?;
        let session_dir = self.session_dir(&request.session)?;
        let socket = session_dir.join(SOCKET);

        if UnixStream::connect(&socket).is_ok() {
            return Err(SpawnError::Conflict(format!(
                "a holder already runs for session {}",
                request.session
            )));
        }

        let mut env = lent_env();

        if let Some(var) = request.engine_kind.account_var()
            && let Some(account) = &request.account
        {
            env.push((var.into(), self.account_dir(account)?.into()));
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

        start_holder(&argv, env, &session_dir).await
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

    fn work_dir(&self, request: &HolderRequest) -> Result<PathBuf, SpawnError> {
        match &request.project {
            Some(name) => project_dir(&self.projects_root, name)
                .map_err(|error| SpawnError::BadRequest(error.0)),
            None => private_dir(&self.state_dir.join("scratch").join(&request.session)),
        }
    }

    fn session_dir(&self, session: &str) -> Result<PathBuf, SpawnError> {
        private_dir(&self.state_dir.join("sessions").join(session))
    }

    fn account_dir(&self, name: &str) -> Result<PathBuf, SpawnError> {
        check_name("account", name).map_err(|error| SpawnError::BadRequest(error.0))?;

        private_dir(&self.state_dir.join("accounts").join(name))
    }
}

fn private_dir(path: &Path) -> Result<PathBuf, SpawnError> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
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
        Box::pin(async move {
            check_import_path(path, &self.projects_root)
                .map_err(|error| SpawnError::BadRequest(error.0))
        })
    }
}
