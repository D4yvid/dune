//! The direct spawner's [`Spawner`] implementation.

use std::path::{Path, PathBuf};
use std::time::Duration;

use dune_launcher::policy::check_import_path;

use super::direct::{DELETE_LIMIT, DirectSpawner, SPAWN_LIMIT};
use super::direct_fs::{blocking, remove_dir, remove_session_dirs, remove_worktree};
use super::{HolderHandle, HolderRequest, MergeOutcome, SpawnFuture, Spawner, WorktreeHandle};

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
        Box::pin(self.kill(session))
    }

    fn close_session<'a>(&'a self, session: &'a str) -> SpawnFuture<'a, ()> {
        Box::pin(async move {
            self.kill(session).await?;

            // The scratch dir stays: a closed session can be reopened and resumed.
            remove_dir(&self.state_dir.join("sessions").join(session)).await
        })
    }

    fn delete_session<'a>(
        &'a self,
        session: &'a str,
        project: Option<&'a str>,
        worktree_base: Option<&'a str>,
    ) -> SpawnFuture<'a, bool> {
        Box::pin(async move {
            self.kill(session).await?;
            remove_session_dirs(&self.state_dir, session).await?;

            if let Some(project) = project {
                self.forget_env(project, session).await;
            }

            match (project, worktree_base) {
                (Some(project), Some(base)) => {
                    remove_worktree(&self.git, &self.projects_root, project, session, base).await
                }
                _ => Ok(false),
            }
        })
    }

    fn create_worktree<'a>(
        &'a self,
        project: &'a str,
        session: &'a str,
        base: &'a str,
    ) -> SpawnFuture<'a, WorktreeHandle> {
        Box::pin(self.new_worktree(project, session, base))
    }

    fn merge_worktree<'a>(
        &'a self,
        project: &'a str,
        session: &'a str,
        base: &'a str,
        into: Option<&'a str>,
    ) -> SpawnFuture<'a, MergeOutcome> {
        Box::pin(self.merge(project, session, base, into))
    }

    fn build_env<'a>(
        &'a self,
        project: &'a str,
        session: Option<&'a str>,
    ) -> SpawnFuture<'a, PathBuf> {
        Box::pin(self.build(project, session))
    }

    fn remove_env<'a>(&'a self, project: &'a str) -> SpawnFuture<'a, ()> {
        Box::pin(self.forget_project_env(project))
    }

    fn spawn_limit(&self) -> Duration {
        SPAWN_LIMIT
    }

    fn delete_limit(&self) -> Duration {
        DELETE_LIMIT
    }

    fn projects_root(&self) -> Option<&Path> {
        Some(&self.projects_root)
    }
}
