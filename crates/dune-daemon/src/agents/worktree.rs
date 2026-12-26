//! Worktree sessions: the worktree a `session.start` with `mode: worktree` makes before its row
//! exists, and `session.merge`, which brings the session's committed work back into its base.

use std::path::PathBuf;

use dune_launcher::policy::check_branch;
use dune_launcher::read_small;
use dune_proto::model::session::{MergeResult, WorkMode};
use dune_proto::{ErrorCode, Reply};
use dune_store::projects::ProjectRow;

use super::connect::delete_session;
use super::delete::{folder_name, project_folder};
use super::manager::bad;
use super::plan::worktree_base;
use super::projects::{spawn_failure, unavailable};
use super::stored::stored;
use super::{MergeOutcome, SpawnError};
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
    /// What the owner should know about the checkout (LFS pointers), for the session's notice.
    pub notice: Option<String>,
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
    let created = spawner.create_worktree(&folder, id, &base).await;
    let mut placement = Placement {
        folder: Some(folder),
        base: Some(base),
        ..Placement::default()
    };

    let made = match created {
        Ok(made) => made,
        Err(error) => {
            // A create that timed out or failed midway may have made the worktree (a launcher
            // that finished after the daemon stopped waiting): it goes again, best effort.
            // Refused names or a taken place made nothing of this session's.
            if !matches!(error, SpawnError::BadRequest(_) | SpawnError::Conflict(_)) {
                unplace(state, id, &placement).await;
            }

            return Err(spawn_failure(state, error));
        }
    };

    placement.workdir = Some(made.workdir.display().to_string());
    placement.branch = Some(made.branch);
    placement.notice = (!made.warnings.is_empty()).then(|| made.warnings.join("; "));

    Ok(placement)
}

/// Removes what [`place`] made (or may have made) for the session `id`, whose create failed
/// midway or whose row could not be stored.
pub(super) async fn unplace(state: &SharedState, id: &str, placement: &Placement) {
    let (Some(spawner), Some(_)) = (state.spawner.as_deref(), &placement.base) else {
        return;
    };

    let made = (placement.folder.as_deref(), placement.base.as_deref());

    delete_session(spawner, id, made).await;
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

/// The branch a `HEAD` file names; `None` for a detached one, or for a name git would refuse
/// (a reftable repo's `HEAD` names `refs/heads/.invalid`).
fn branch_of(head: &str) -> Option<String> {
    head.trim_end()
        .strip_prefix("ref: refs/heads/")
        .filter(|name| check_branch(name).is_ok())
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
    let _merging = state.sessions.begin_merge(id)?;
    // Read again under the mark: a delete that finished before it leaves no row to merge.
    let (row, _) = stored(state, id).await?;
    let project = project_folder(state, row.project_id)
        .await?
        .ok_or_else(|| bad("the session's project is gone"))?;

    let outcome = spawner
        .merge_worktree(&project, id, &base, into)
        .await
        .map_err(|error| spawn_failure(state, error))?;

    after_merge(state, &project, &outcome).await;

    Ok(MergeResult {
        commit: outcome.commit,
        conflicts: outcome.conflicts,
        uncommitted: outcome.uncommitted,
        warnings: outcome.warnings,
    })
}

/// What follows every merge that did not fail: a merge that changed `.dune/packages.nix`
/// rebuilds the project's package set in the background, and logs how it went.
pub(crate) async fn after_merge(state: &SharedState, project: &str, outcome: &MergeOutcome) {
    if !outcome.packages_changed {
        return;
    }

    let Some(spawner) = state.spawner.clone() else {
        return;
    };
    let project = project.to_owned();

    tokio::spawn(async move {
        match spawner.build_env(&project, None).await {
            Ok(path) => tracing::info!(project, path = %path.display(), "rebuilt the package set"),
            Err(error) => tracing::warn!(project, %error, "cannot rebuild the package set"),
        }
    });
}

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
        // A reftable repo's HEAD names `refs/heads/.invalid`: no branch git would accept.
        assert_eq!(branch_of("ref: refs/heads/.invalid\n"), None);
        assert_eq!(branch_of("ref: refs/heads/a..b\n"), None);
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
