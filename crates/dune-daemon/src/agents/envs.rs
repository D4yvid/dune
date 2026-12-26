//! Project package sets: `project.env.build`, the MCP tool `env_build` and the direct spawner's
//! build. The launcher builds in the project's sandbox; the direct spawner (development only)
//! runs the same `nix build` ([`build_argv`]) on host paths.

use std::ffi::OsString;
use std::path::PathBuf;

use dune_launcher::engines::cap_message;
use dune_launcher::envs::{
    BUILD_LIMIT, NIX_CONFIG, build_argv, built_path, check_work_path, link_env, link_name,
    packages_dir, remove_link, session_env,
};
use dune_launcher::sandboxed::{Failure, Output, run_child};
use dune_proto::Reply;
use dune_store::projects;
use dune_store::sessions::SessionRow;

use super::SpawnError;
use super::delete::{folder_name, project_folder};
use super::direct::DirectSpawner;
use super::direct_fs::private_dir;
use super::direct_run::lent_env;
use super::manager::bad;
use super::projects::{spawn_failure, unavailable};
use crate::server::{Failure as CommandFailure, SharedState};

const NO_PROJECT: &str = "env_build needs a project: this session has none";

/// `project.env.build`: builds the project's package set from its folder.
pub(crate) async fn handle_build(
    state: &SharedState,
    project_id: String,
) -> Result<Reply, CommandFailure> {
    let spawner = state.spawner.as_deref().ok_or_else(unavailable)?;
    let project = state
        .read(move |reader| projects::get_project(reader, &project_id))
        .await
        .map_err(|error| CommandFailure::internal(&error))?
        .ok_or_else(|| bad("unknown project"))?;
    let folder = folder_name(&project.path).ok_or_else(|| bad("unknown project"))?;
    let path = spawner
        .build_env(&folder, None)
        .await
        .map_err(|error| spawn_failure(state, error))?;

    Ok(Reply::ProjectEnv {
        path: path.display().to_string(),
    })
}

/// The MCP tool `env_build`: builds the package set of the calling session, in its worktree
/// when it has one, else in its project. The answer is the text the agent sees.
pub(crate) async fn build_for_session(
    state: &SharedState,
    session: &SessionRow,
) -> Result<String, String> {
    let spawner = state.spawner.as_deref().ok_or("agents need the launcher")?;
    let folder = project_folder(state, session.project_id.clone())
        .await
        .map_err(|failure| failure.message().to_owned())?
        .ok_or(NO_PROJECT)?;
    let worktree = (session.mode == "worktree").then_some(session.id.as_str());
    let built = spawner.build_env(&folder, worktree).await;
    let path = built
        .map_err(|error| spawn_failure(state, error).message().to_owned())?
        .display()
        .to_string();

    Ok(format!(
        "built {path}; new sessions get {path}/bin on PATH; \
         in this session prefix your commands with PATH={path}/bin:$PATH"
    ))
}

impl DirectSpawner {
    fn envs_dir(&self) -> PathBuf {
        self.state_dir.join("envs")
    }

    /// Builds the package set on the host and links it under `<state dir>/envs/`. The links are
    /// not garbage collector roots: this spawner is for development.
    pub(super) async fn build(
        &self,
        project: &str,
        session: Option<&str>,
    ) -> Result<PathBuf, SpawnError> {
        let (root, name, owner) = (
            self.projects_root.clone(),
            project.to_owned(),
            session.map(str::to_owned),
        );
        let work =
            tokio::task::spawn_blocking(move || packages_dir(&root, &name, owner.as_deref()))
                .await
                .map_err(|error| SpawnError::Internal(error.to_string()))?
                .map_err(|error| SpawnError::BadRequest(error.0))?;

        check_work_path(&work).map_err(|error| SpawnError::BadRequest(error.0))?;

        let path = self.run_nix(&work).await?;
        let dir = private_dir(&self.envs_dir()).await?;
        let (link, target) = (link_name(project, session), PathBuf::from(&path));
        let linked = tokio::task::spawn_blocking(move || link_env(&dir, &link, &target)).await;

        match linked {
            Ok(Ok(())) => Ok(PathBuf::from(path)),
            Ok(Err(error)) => Err(SpawnError::Internal(format!(
                "cannot link the environment: {error}"
            ))),
            Err(error) => Err(SpawnError::Internal(error.to_string())),
        }
    }

    /// `nix build` of the package set in `work`; the store path it printed.
    async fn run_nix(&self, work: &std::path::Path) -> Result<String, SpawnError> {
        let argv = build_argv(self.nix.as_ref(), &self.nixpkgs, work);
        let mut command = tokio::process::Command::new(&self.nix);

        command
            .args(argv.iter().skip(1))
            .env_clear()
            .envs(lent_env())
            .env("NIXPKGS_ALLOW_UNFREE", "1")
            .env("NIX_CONFIG", NIX_CONFIG)
            .current_dir("/");

        let output = run_child(command, BUILD_LIMIT)
            .await
            .and_then(Output::check)
            .map_err(|failure| failed("nix build", &failure))?;
        let path = built_path(&output.stdout)
            .map_err(|message| SpawnError::Internal(cap_message(&message).to_owned()))?;

        Ok(path.to_owned())
    }

    /// Removes the env link of a deleted worktree session; a failure is logged.
    pub(super) async fn forget_env(&self, project: &str, session: &str) {
        let (dir, project, session) = (self.envs_dir(), project.to_owned(), session.to_owned());
        let removed =
            tokio::task::spawn_blocking(move || remove_link(&dir, &project, Some(&session))).await;

        if let Ok(Err(error)) | Err(error) = removed.map_err(std::io::Error::other) {
            tracing::warn!(%error, "cannot remove a session's env link");
        }
    }

    /// Removes the project's env link.
    pub(super) async fn forget_project_env(&self, project: &str) -> Result<(), SpawnError> {
        let (dir, project) = (self.envs_dir(), project.to_owned());

        tokio::task::spawn_blocking(move || remove_link(&dir, &project, None))
            .await
            .map_err(|error| SpawnError::Internal(error.to_string()))?
            .map_err(|error| SpawnError::Internal(format!("cannot remove the env link: {error}")))
    }

    /// Puts the project's built package set first on the holder's `PATH` (what the launcher's
    /// sandbox does), so `env_build`'s answer is true in development too.
    pub(super) fn put_env_on_path(
        &self,
        env: &mut [(OsString, OsString)],
        request: &super::HolderRequest,
    ) {
        let Some(project) = request.project.as_deref() else {
            return;
        };
        let session = request.worktree.then_some(request.session.as_str());
        let Some(store) = session_env(&self.envs_dir(), project, session) else {
            return;
        };

        for (_, value) in env.iter_mut().filter(|(name, _)| name == "PATH") {
            let mut path = store.join("bin").into_os_string();

            path.push(":");
            path.push(&*value);
            *value = path;
        }
    }
}

fn failed(what: &str, failure: &Failure) -> SpawnError {
    let message = format!("{what} failed: {}", failure.message);

    SpawnError::Internal(cap_message(&message).to_owned())
}

/// What a merge that changed `.dune/packages.nix` asks of the project's package set.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Refresh {
    Build,
    /// The merge deleted the package set: its link goes.
    Remove,
    Skip(String),
}

/// Decides from the branch checked out in the project folder (`head`), the merged `base` and
/// whether the folder has a package set. The folder only shows what its own branch holds.
pub(super) fn refresh(head: Option<&str>, base: &str, packages: bool) -> Refresh {
    match head {
        None => Refresh::Skip("the project folder has no current branch".to_owned()),
        Some(head) if head != base => Refresh::Skip(format!(
            "{base} is not the branch checked out in the project folder ({head})"
        )),
        Some(_) if packages => Refresh::Build,
        Some(_) => Refresh::Remove,
    }
}

/// After a merge that changed `.dune/packages.nix`: rebuilds the project's package set in the
/// background, or drops its link when the merge deleted the file, and logs how it went. A base
/// that is not checked out leaves the project folder as it was: nothing to rebuild.
pub(super) async fn refresh_after_merge(state: &SharedState, project: &str, base: &str) {
    let Some(spawner) = state.spawner.clone() else {
        return;
    };
    let Some(folder) = spawner.projects_root().map(|root| root.join(project)) else {
        return;
    };
    let head = super::worktree::current_branch(folder.clone()).await.ok();
    let file = folder.join(dune_launcher::envs::PACKAGES_FILE);
    let packages = tokio::task::spawn_blocking(move || {
        std::fs::symlink_metadata(file).is_ok_and(|meta| meta.is_file())
    })
    .await
    .unwrap_or(false);
    let action = refresh(head.as_deref(), base, packages);
    let project = project.to_owned();

    tokio::spawn(async move {
        let result = match &action {
            Refresh::Build => spawner.build_env(&project, None).await.map(|path| {
                tracing::info!(project, path = %path.display(), "rebuilt the package set");
            }),
            Refresh::Remove => spawner.remove_env(&project).await.map(|()| {
                tracing::info!(project, "the package set is gone: removed its env link");
            }),
            Refresh::Skip(reason) => {
                tracing::info!(project, reason, "skipped the package set rebuild");

                Ok(())
            }
        };

        if let Err(error) = result {
            tracing::warn!(project, %error, "cannot refresh the package set");
        }
    });
}
