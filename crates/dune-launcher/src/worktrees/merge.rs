//! Merging a session's branch back into its base without touching a work tree that has
//! uncommitted changes: the merge is computed with `merge-tree` and `commit-tree`, then the base
//! advances by fast-forward where it is checked out, or by a checked `update-ref` where not.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::guard::{GIT_LIMIT, Git, words};
use super::parse::{merge_tree, object_id, porcelain_count, worktree_list};
use super::{CHECKOUT_LIMIT, GitRun, RepoPaths, check_names, resolve};
use crate::policy::{WORKTREES_DIR, check_session_id, worktree_branch};
use crate::protocol::MergeOutcome;
use crate::sandboxed::Failure;

/// Why a merge changed nothing; each carries a readable reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergeRefusal {
    /// The base is checked out in a work tree with uncommitted changes.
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

    let git = Git::open(run).await?;
    let branch = worktree_branch(session);
    let old = resolve(&git, &format!("refs/heads/{base}^{{commit}}"))
        .await?
        .ok_or_else(|| Failure::bad_request(format!("unknown base {base}")))?;
    let tip = resolve(&git, &format!("refs/heads/{branch}^{{commit}}"))
        .await?
        .ok_or_else(|| Failure::bad_request(format!("no branch {branch}")))?;

    let mut outcome = MergeOutcome {
        uncommitted: uncommitted(&git, &paths.worktree(session)).await?,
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

    advance(&git, paths, base, into, &old, &commit).await?;

    let changed = git
        .ok(
            words(&[
                "diff",
                "--name-only",
                "--no-ext-diff",
                "--no-textconv",
                &old,
                &commit,
                "--",
                ".dune/packages.nix",
            ]),
            GIT_LIMIT,
        )
        .await?;

    outcome.packages_changed = !changed.stdout.trim().is_empty();
    outcome.commit = Some(commit);

    Ok(outcome)
}

/// The entries of `git status --porcelain` in the work tree `dir`.
async fn uncommitted(git: &Git<'_>, dir: &Path) -> Result<u32, Failure> {
    let status = git
        .ok(
            in_dir(dir, &["status", "--porcelain", "--ignore-submodules=all"]),
            GIT_LIMIT,
        )
        .await?;

    Ok(porcelain_count(&status.stdout))
}

/// `git -C <dir> --work-tree <dir> <args>`: the work tree is `dir` whatever `core.worktree`
/// the repo's config names.
fn in_dir(dir: &Path, args: &[&str]) -> Vec<OsString> {
    let mut argv = vec![
        OsString::from("-C"),
        dir.into(),
        "--work-tree".into(),
        dir.into(),
    ];

    argv.extend(words(args));

    argv
}

/// Moves `base` from `old` to `commit` where it is: by fast-forward in the work tree that has
/// it checked out (the project folder, or the worktree of `into`), else by `update-ref`.
async fn advance(
    git: &Git<'_>,
    paths: &RepoPaths,
    base: &str,
    into: Option<&str>,
    old: &str,
    commit: &str,
) -> Result<(), MergeRefusal> {
    let listed = git
        .ok(words(&["worktree", "list", "--porcelain"]), GIT_LIMIT)
        .await?;
    let list = worktree_list(&listed.stdout);
    let holder = list
        .iter()
        .position(|tree| tree.branch.as_deref() == Some(base));

    let Some(index) = holder else {
        let target = format!("refs/heads/{base}");

        git.ok(words(&["update-ref", &target, commit, old]), GIT_LIMIT)
            .await?;

        return Ok(());
    };

    if index == 0 {
        let dirty = format!("the project folder has uncommitted changes on {base}");

        return fast_forward(git, &paths.repo, dirty, commit).await;
    }

    match into.filter(|into| list[index].path.ends_with(into_tail(paths, into))) {
        Some(into) => {
            let dirty = format!("the worktree of {into} has uncommitted changes");

            fast_forward(git, &paths.worktree(into), dirty, commit).await
        }
        None => Err(MergeRefusal::CheckedOut(format!(
            "{base} is checked out in another worktree"
        ))),
    }
}

/// `.dune-worktrees/<project>/<into>`: how the worktree of `into` ends, wherever git shows it.
fn into_tail(paths: &RepoPaths, into: &str) -> PathBuf {
    let project = paths.worktrees.file_name().unwrap_or_default();

    Path::new(WORKTREES_DIR).join(project).join(into)
}

/// A clean check of the tracked files in `dir`, then `merge --ff-only <commit>` there.
async fn fast_forward(
    git: &Git<'_>,
    dir: &Path,
    dirty: String,
    commit: &str,
) -> Result<(), MergeRefusal> {
    let status = git
        .ok(
            in_dir(
                dir,
                &[
                    "status",
                    "--porcelain",
                    "--untracked-files=no",
                    "--ignore-submodules=all",
                ],
            ),
            GIT_LIMIT,
        )
        .await?;

    if !status.stdout.trim().is_empty() {
        return Err(MergeRefusal::Dirty(dirty));
    }

    let args = [
        "merge",
        "--ff-only",
        "--quiet",
        "--no-stat",
        "--no-verify-signatures",
        commit,
    ];

    git.ok(in_dir(dir, &args), CHECKOUT_LIMIT).await?;

    Ok(())
}
