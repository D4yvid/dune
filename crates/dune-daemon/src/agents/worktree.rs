//! Worktree sessions: the worktree a `session.start` with `mode: worktree` makes before its row
//! exists, and `session.merge`, which brings the session's committed work back into its base.

use std::path::{Path, PathBuf};

use dune_launcher::read_small;
use dune_proto::model::session::{MergeResult, WorkMode};
use dune_proto::{ErrorCode, Reply};
use dune_store::projects::ProjectRow;

use super::MergeOutcome;
use super::connect::delete_session;
use super::delete::project_folder;
use super::manager::bad;
use super::plan::worktree_base;
use super::projects::{spawn_failure, unavailable};
use super::stored::stored;
use crate::server::{Failure, SharedState};

/// The longest `.git/HEAD` read.
const HEAD_BYTES: usize = 4 << 10;
const NO_BRANCH: &str = "the project has no current branch; pass base";

/// Where a new session works, as its row stores it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Placement {
    /// The project folder's name, for a worktree.
    folder: Option<String>,
    pub workdir: Option<String>,
    pub branch: Option<String>,
    pub base: Option<String>,
}

impl Placement {
    /// The stored mode.
    pub fn mode(&self) -> &'static str {
        if self.base.is_some() {
            "worktree"
        } else {
            "project-root"
        }
    }
}

/// Makes the worktree of the new session `id` when `mode` asks for one: from `base`, else from
/// the project's current branch. A project-root session gets an empty placement.
pub(super) async fn place(
    state: &SharedState,
    id: &str,
    project: Option<&ProjectRow>,
    mode: Option<WorkMode>,
    base: Option<String>,
) -> Result<Placement, Failure> {
    match mode {
        None | Some(WorkMode::ProjectRoot) if base.is_none() => return Ok(Placement::default()),
        None | Some(WorkMode::ProjectRoot) => {
            return Err(bad("only a worktree session has a base"));
        }
        Some(WorkMode::Worktree) => {}
        Some(WorkMode::Unknown) => return Err(bad("unknown session mode")),
    }

    let project = project.ok_or_else(|| bad("a worktree session needs a project"))?;
    let folder = folder_name(&project.path).ok_or_else(|| bad("unknown project"))?;
    let base = match base {
        Some(base) => base,
        None => current_branch(PathBuf::from(&project.path)).await?,
    };

    let spawner = state.spawner.as_deref().ok_or_else(unavailable)?;
    let made = spawner
        .create_worktree(&folder, id, &base)
        .await
        .map_err(|error| spawn_failure(state, error))?;

    Ok(Placement {
        folder: Some(folder),
        workdir: Some(made.workdir.display().to_string()),
        branch: Some(made.branch),
        base: Some(base),
    })
}

/// Removes what [`place`] made for the session `id`, whose row could not be stored.
pub(super) async fn unplace(state: &SharedState, id: &str, placement: &Placement) {
    let (Some(spawner), Some(_)) = (state.spawner.as_deref(), &placement.base) else {
        return;
    };

    let made = (placement.folder.as_deref(), placement.base.as_deref());

    delete_session(spawner, id, made).await;
}

/// The folder name of a project path: the name the spawner knows it by.
pub(super) fn folder_name(path: &str) -> Option<String> {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

/// The branch checked out in the project folder, from its `.git/HEAD` (read without following a
/// symlink). A detached HEAD has none.
async fn current_branch(project: PathBuf) -> Result<String, Failure> {
    let read =
        tokio::task::spawn_blocking(move || read_small(&project, &[".git"], "HEAD", HEAD_BYTES))
            .await
            .map_err(|error| Failure::internal(&error))?;

    match read {
        Ok(Some(head)) => branch_of(&head).ok_or_else(|| bad(NO_BRANCH)),
        Ok(None) => Err(bad(NO_BRANCH)),
        Err(error) => Err(Failure::new(
            ErrorCode::BadRequest,
            &format!("cannot read the project's current branch: {error}"),
        )),
    }
}

/// The branch a `HEAD` file names; `None` for a detached one.
fn branch_of(head: &str) -> Option<String> {
    head.trim_end()
        .strip_prefix("ref: refs/heads/")
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

/// `session.merge`.
pub(super) async fn merge(state: &SharedState, id: &str) -> Result<Reply, Failure> {
    let result = merge_session(state, id, None).await?;

    Ok(Reply::SessionMerged { result })
}

/// Merges the branch of the worktree session `id` into its base, whatever the session's state:
/// only committed work merges. `into` names the worktree session whose branch the base is.
pub(crate) async fn merge_session(
    state: &SharedState,
    id: &str,
    into: Option<&str>,
) -> Result<MergeResult, Failure> {
    let spawner = state.spawner.as_deref().ok_or_else(unavailable)?;
    let (row, _) = stored(state, id).await?;
    let base = worktree_base(&row).ok_or_else(|| bad("only worktree sessions merge"))?;
    let project = project_folder(state, row.project_id)
        .await?
        .ok_or_else(|| bad("the session's project is gone"))?;

    let outcome = spawner
        .merge_worktree(&project, id, &base, into)
        .await
        .map_err(|error| spawn_failure(state, error))?;

    for warning in &outcome.warnings {
        tracing::warn!(session = id, %warning, "merge");
    }

    after_merge(state, &project, &outcome).await;

    Ok(MergeResult {
        commit: outcome.commit,
        conflicts: outcome.conflicts,
        uncommitted: outcome.uncommitted,
    })
}

/// What follows every merge that did not fail; nothing yet (the project's packages come later).
pub(crate) async fn after_merge(_state: &SharedState, _project: &str, _outcome: &MergeOutcome) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_names_its_branch_unless_detached() {
        assert_eq!(branch_of("ref: refs/heads/main\n").as_deref(), Some("main"));
        assert_eq!(
            branch_of("ref: refs/heads/feature/x\n").as_deref(),
            Some("feature/x")
        );
        assert_eq!(
            branch_of("0123456789abcdef0123456789abcdef01234567\n"),
            None
        );
        assert_eq!(branch_of("ref: refs/heads/\n"), None);
        assert_eq!(branch_of("ref: refs/remotes/origin/main\n"), None);
    }

    #[test]
    fn only_a_worktree_placement_is_a_worktree() {
        let worktree = Placement {
            base: Some("main".into()),
            ..Placement::default()
        };

        assert_eq!(Placement::default().mode(), "project-root");
        assert_eq!(worktree.mode(), "worktree");
    }
}
