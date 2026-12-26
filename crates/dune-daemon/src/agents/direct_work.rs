//! The direct spawner's git on projects: a new project's first commit, and the worktrees of
//! sessions, through [`DirectGit`] on host paths (dev only; the same guarded git logic as the
//! launcher's).

use std::path::PathBuf;

use dune_launcher::projects::start_steps;
use dune_launcher::sandboxed::Output;
use dune_launcher::worktrees::{self, GitRun, MergeRefusal};

use super::direct::{COMMAND_LIMIT, DirectSpawner};
use super::direct_fs::spawn_error;
use super::direct_git::DirectGit;
use super::{MergeOutcome, SpawnError, WorktreeHandle};

impl DirectSpawner {
    fn project_git(&self, project: &str) -> Result<DirectGit, SpawnError> {
        DirectGit::new(&self.git, &self.projects_root, project).map_err(spawn_error)
    }

    /// A new repository `<root>/<name>` on `main`, with a first empty commit that worktrees
    /// branch from. A failure after the folder is made removes it: the name was free.
    pub(super) async fn create(&self, name: &str) -> Result<PathBuf, SpawnError> {
        let target = self.new_target(name).await?;

        tokio::fs::create_dir(&target).await.map_err(|error| {
            SpawnError::Internal(format!("cannot make {}: {error}", target.display()))
        })?;

        if let Err(error) = self.start_repo(name).await {
            let _ = tokio::fs::remove_dir_all(&target).await;

            return Err(error);
        }

        Ok(target)
    }

    async fn start_repo(&self, name: &str) -> Result<(), SpawnError> {
        let run = self.project_git(name)?;

        for step in start_steps() {
            run.git(step, Vec::new(), COMMAND_LIMIT)
                .await
                .and_then(Output::check)
                .map_err(|failure| {
                    SpawnError::Internal(format!("git init failed: {}", failure.message))
                })?;
        }

        Ok(())
    }

    pub(super) async fn new_worktree(
        &self,
        project: &str,
        session: &str,
        base: &str,
    ) -> Result<WorktreeHandle, SpawnError> {
        let run = self.project_git(project)?;
        let created = worktrees::create(&run, run.paths(), session, base)
            .await
            .map_err(spawn_error)?;

        for warning in created.warnings {
            tracing::warn!(session, %warning, "worktree checkout");
        }

        Ok(WorktreeHandle {
            workdir: run.paths().worktree(session),
            branch: created.branch,
        })
    }

    pub(super) async fn merge(
        &self,
        project: &str,
        session: &str,
        base: &str,
        into: Option<&str>,
    ) -> Result<MergeOutcome, SpawnError> {
        let run = self.project_git(project)?;

        worktrees::merge(&run, run.paths(), session, base, into)
            .await
            .map_err(|refusal| match refusal {
                MergeRefusal::Dirty(reason) | MergeRefusal::CheckedOut(reason) => {
                    SpawnError::Conflict(reason)
                }
                MergeRefusal::Failed(failure) => spawn_error(failure),
            })
    }
}
