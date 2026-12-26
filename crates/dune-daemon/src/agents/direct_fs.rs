//! The direct spawner's folders: made private, removed, and path checks run off the async
//! workers.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use dune_launcher::policy::{check_branch, check_name, check_session_id};
use dune_launcher::sandboxed::{Failure, FailureKind};
use dune_launcher::worktrees;

use super::SpawnError;
use super::direct_git::{DirectGit, remove_worktree_dir};

/// Runs a policy check (it resolves symlinks on disk) off the async workers.
pub async fn blocking(
    check: impl FnOnce() -> Result<PathBuf, dune_launcher::policy::PolicyError> + Send + 'static,
) -> Result<PathBuf, SpawnError> {
    match tokio::task::spawn_blocking(check).await {
        Ok(checked) => checked.map_err(|error| SpawnError::BadRequest(error.0)),
        Err(error) => Err(SpawnError::Internal(format!("path check failed: {error}"))),
    }
}

/// Removes `path` and everything in it; a missing one is no error.
pub async fn remove_dir(path: &Path) -> Result<(), SpawnError> {
    match tokio::fs::remove_dir_all(path).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(SpawnError::Internal(format!(
            "cannot remove {}: {error}",
            path.display()
        ))),
    }
}

pub async fn private_dir(path: &Path) -> Result<PathBuf, SpawnError> {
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

/// The session dir and the scratch dir of `session`.
pub async fn remove_session_dirs(state_dir: &Path, session: &str) -> Result<(), SpawnError> {
    check_session_id(session).map_err(|error| SpawnError::BadRequest(error.0))?;

    remove_dir(&state_dir.join("sessions").join(session)).await?;
    remove_dir(&state_dir.join("scratch").join(session)).await
}

/// The worktree of `session` in `project` and, when `base` has it all, its branch; whether the
/// branch was kept. A project folder that is gone leaves no branch to keep: only the worktree
/// folder goes.
pub async fn remove_worktree(
    git: &OsStr,
    root: &Path,
    project: &str,
    session: &str,
    base: &str,
) -> Result<bool, SpawnError> {
    let bad = |error: dune_launcher::policy::PolicyError| SpawnError::BadRequest(error.0);

    check_name("project", project).map_err(bad)?;
    check_branch(base).map_err(bad)?;
    check_session_id(session).map_err(bad)?;

    let run = match DirectGit::new(git, root, project) {
        Ok(run) => run,
        // Only a project folder that is not there leaves just a worktree folder to remove; any
        // other refusal (a link out of the root, say) stops the delete.
        Err(_) if absent(&root.join(project)).await => {
            remove_worktree_dir(root.to_owned(), project.to_owned(), session.to_owned())
                .await
                .map_err(spawn_error)?;

            return Ok(false);
        }
        Err(failure) => return Err(spawn_error(failure)),
    };

    worktrees::remove(&run, run.paths(), session, base)
        .await
        .map_err(spawn_error)
}

/// A failed git step as a spawner error.
pub fn spawn_error(failure: Failure) -> SpawnError {
    match failure.kind {
        FailureKind::BadRequest => SpawnError::BadRequest(failure.message),
        FailureKind::Failed => SpawnError::Internal(failure.message),
        FailureKind::TimedOut => SpawnError::Internal(format!("timed out: {}", failure.message)),
    }
}

/// Whether nothing at all is at `path` (a dangling symlink is something).
async fn absent(path: &Path) -> bool {
    matches!(
        tokio::fs::symlink_metadata(path).await,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound
    )
}
