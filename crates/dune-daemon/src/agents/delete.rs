//! `session.delete`: the session is marked (so nothing brings it back), closed through its
//! task (a working turn dies with the agent), cleaned up through the spawner (holder, session
//! dir, scratch dir, worktree), and only then removed from the store.

use dune_launcher::policy::worktree_branch;
use dune_proto::{ErrorCode, Event, Reply};
use dune_store::{projects, sessions};

use super::plan::worktree_base;
use super::projects::{spawn_failure, unavailable};
use super::routes::close_with;
use super::stored::stored;
use crate::server::{Failure, SharedState};

/// Deletes the stored session `id`. A failure of the spawner leaves the row (closed), so a
/// retry works.
pub(super) async fn delete(state: &SharedState, id: &str) -> Result<Reply, Failure> {
    let spawner = state.spawner.as_deref().ok_or_else(unavailable)?;
    // Read first: an unknown id or a store error fails before anything is marked or raised.
    let (row, _) = stored(state, id).await?;
    let mut marked = state
        .sessions
        .begin_delete(id)
        .map_err(|reason| Failure::new(ErrorCode::Conflict, reason))?;

    let base = worktree_base(&row);
    let project = project_folder(state, row.project_id).await?;

    close_with(state, id, true).await?;

    let kept = spawner
        .delete_session(id, project.as_deref(), base.as_deref())
        .await
        .map_err(|error| spawn_failure(state, error))?;

    if kept {
        tracing::info!(
            session = id,
            branch = worktree_branch(id),
            "kept the branch of the deleted session: it has work its base does not"
        );
    }

    forget(state, id).await?;
    marked.commit();

    Ok(Reply::Ok)
}

/// The folder name of the session's project, the name the spawner knows it by.
pub(super) async fn project_folder(
    state: &SharedState,
    project_id: Option<String>,
) -> Result<Option<String>, Failure> {
    let Some(project_id) = project_id else {
        return Ok(None);
    };

    let project = state
        .read(move |reader| projects::get_project(reader, &project_id))
        .await
        .map_err(|error| Failure::internal(&error))?;

    Ok(project.and_then(|project| folder_name(&project.path)))
}

/// The folder name of a project path: the name the spawner knows it by.
pub(super) fn folder_name(path: &str) -> Option<String> {
    std::path::Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

/// Removes the row and its transcript, and announces it.
async fn forget(state: &SharedState, id: &str) -> Result<(), Failure> {
    let stored_id = id.to_owned();

    state
        .store
        .write(move |tx| sessions::delete_session(tx, &stored_id))
        .await
        .map_err(|error| Failure::internal(&error))?;

    if let Err(error) = state.hub.publish(Event::SessionDeleted {
        session_id: id.to_owned(),
    }) {
        tracing::error!(%error, "cannot publish a session deletion");
    }

    Ok(())
}
