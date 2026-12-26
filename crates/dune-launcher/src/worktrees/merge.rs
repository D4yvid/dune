//! Merging a session's branch back into its base without touching a work tree that has
//! uncommitted changes: the merge is computed with `merge-tree` and `commit-tree`, then the base
//! advances by fast-forward where it is checked out, or by a checked `update-ref` where not
//! (`advance.rs`).

use super::advance::advance;
use super::guard::{GIT_LIMIT, Git, LFS_WARNING, Place, words};
use super::parse::{merge_tree, object_id, porcelain_count};
use super::{Entry, GitRun, RepoPaths, check_names, resolve};
use crate::policy::{check_session_id, worktree_branch};
use crate::protocol::MergeOutcome;
use crate::sandboxed::Failure;

/// Why a merge changed nothing; each carries a readable reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergeRefusal {
    /// The base is checked out in a work tree with uncommitted changes (or untracked files the
    /// merge would overwrite).
    Dirty(String),
    /// The base is checked out in a worktree other than the project folder and `into`.
    CheckedOut(String),
    /// A git step failed unexpectedly, or timed out.
    Failed(Failure),
}

impl From<Failure> for MergeRefusal {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}

/// Merges `dune/<session>` into `base`. `into` names the worktree session whose branch `base`
/// is. Conflicts are reported and change nothing.
pub async fn merge(
    run: &dyn GitRun,
    paths: &RepoPaths,
    session: &str,
    base: &str,
    into: Option<&str>,
) -> Result<MergeOutcome, MergeRefusal> {
    check_names(session, base)?;

    if let Some(into) = into {
        check_session_id(into).map_err(|error| Failure::bad_request(error.0))?;
    }

    let git = Git::open(run, paths).await?;
    let branch = worktree_branch(session);
    let old = resolve(&git, &format!("refs/heads/{base}^{{commit}}"))
        .await?
        .ok_or_else(|| Failure::bad_request(format!("unknown base {base}")))?;
    let tip = resolve(&git, &format!("refs/heads/{branch}^{{commit}}"))
        .await?
        .ok_or_else(|| Failure::bad_request(format!("no branch {branch}")))?;

    let mut outcome = MergeOutcome {
        uncommitted: uncommitted(&git, session, &tip).await?,
        ..MergeOutcome::default()
    };

    let ancestor = git
        .run(
            words(&["merge-base", "--is-ancestor", &tip, &old]),
            GIT_LIMIT,
        )
        .await?;

    if ancestor.status == 0 {
        return Ok(outcome);
    }

    let merged = git
        .run(
            words(&[
                "merge-tree",
                "--write-tree",
                "--name-only",
                "--no-messages",
                &old,
                &tip,
            ]),
            GIT_LIMIT,
        )
        .await?;

    let parsed = merge_tree(&merged.stdout).filter(|_| matches!(merged.status, 0 | 1));
    let Some((tree, conflicts)) = parsed else {
        return Err(Failure::failed(merged.stderr_tail.trim().to_owned()).into());
    };

    if merged.status == 1 {
        outcome.conflicts = conflicts;

        return Ok(outcome);
    }

    let message = format!("Merge branch '{branch}' into {base}");
    let made = git
        .ok(
            words(&["commit-tree", &tree, "-p", &old, "-p", &tip, "-m", &message]),
            GIT_LIMIT,
        )
        .await?;
    let commit =
        object_id(&made.stdout).ok_or_else(|| Failure::failed("git commit-tree gave no commit"))?;
    let attrs = git.tree_attrs(&commit).await?;

    advance(&git, base, into, &old, &commit).await?;
    check_moved(&git, base, &commit).await?;

    outcome.packages_changed = packages_changed(&git, &old, &commit).await?;
    outcome.commit = Some(commit);

    if git.names_lfs(&attrs) {
        outcome.warnings.push(LFS_WARNING.to_owned());
    }

    Ok(outcome)
}

/// The entries of `git status --porcelain` in the worktree of `session`, read with the
/// attributes of its branch tip; none when its folder is gone.
async fn uncommitted(git: &Git<'_>, session: &str, tip: &str) -> Result<u32, Failure> {
    match git.runner().worktree_entry(session).await? {
        Entry::Missing => return Ok(0),
        Entry::Folder => {}
        Entry::Other => {
            return Err(Failure::failed(format!(
                "the worktree of {session} is not a plain folder"
            )));
        }
    }

    let attrs = git.tree_attrs(tip).await?;
    let args = words(&["status", "--porcelain", "--ignore-submodules=all"]);
    let status = git
        .exec(Place::Worktree(session), &attrs, args, GIT_LIMIT)
        .await?
        .check()?;

    Ok(porcelain_count(&status.stdout))
}

/// The base must point at the merge now, whatever a work tree's `HEAD` claimed.
async fn check_moved(git: &Git<'_>, base: &str, commit: &str) -> Result<(), Failure> {
    let now = resolve(git, &format!("refs/heads/{base}")).await?;

    if now.as_deref() != Some(commit) {
        return Err(Failure::failed(format!(
            "{base} is at {}, not at the merge {commit}",
            now.as_deref().unwrap_or("nothing")
        )));
    }

    Ok(())
}

/// Whether `.dune/packages.nix` differs between `old` and `commit`.
async fn packages_changed(git: &Git<'_>, old: &str, commit: &str) -> Result<bool, Failure> {
    let changed = git
        .ok(
            words(&[
                "diff",
                "--name-only",
                "--no-ext-diff",
                "--no-textconv",
                old,
                commit,
                "--",
                ".dune/packages.nix",
            ]),
            GIT_LIMIT,
        )
        .await?;

    Ok(!changed.stdout.trim().is_empty())
}
