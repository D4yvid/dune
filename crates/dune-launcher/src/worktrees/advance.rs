//! Moving the base to the merge commit: a fast-forward in the clean work tree that has it
//! checked out (the project folder, or the worktree of `into`), else a checked `update-ref`.

use std::path::{Path, PathBuf};

use super::guard::{GIT_LIMIT, Git, Place, words};
use super::merge::MergeRefusal;
use super::parse::worktree_list;
use super::{CHECKOUT_LIMIT, Entry, RepoPaths};
use crate::policy::WORKTREES_DIR;
use crate::sandboxed::Failure;

/// What git says when a fast-forward would overwrite files in the work tree: the header, and
/// the closing line. git caps the message at 4 KiB, so a long list loses its closing line but
/// keeps the header in the stderr tail (all but `error: Th` of it).
const UNTRACKED_IN_THE_WAY: [&str; 2] = [
    "untracked working tree files would be overwritten",
    "Please move or remove them before you merge.",
];
const CHANGES_IN_THE_WAY: [&str; 2] = [
    "local changes to the following files would be overwritten",
    "Please commit your changes or stash them before you merge.",
];

/// Moves `base` from `old` to `commit` where it is.
pub async fn advance(
    git: &Git<'_>,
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
        let place = Where {
            place: Place::Project,
            name: "the project folder".to_owned(),
            dirty: format!("the project folder has uncommitted changes on {base}"),
        };

        check_head(git, &place, base).await?;

        return fast_forward(git, &place, old, commit).await;
    }

    let tail = |into: &str| into_tail(git.paths(), into);

    match into.filter(|into| list[index].path.ends_with(tail(into))) {
        Some(into) => {
            if git.runner().worktree_entry(into).await? != Entry::Folder {
                return Err(Failure::failed(format!(
                    "the worktree of {into} is not a plain folder"
                ))
                .into());
            }

            let place = Where {
                place: Place::Worktree(into),
                name: format!("the worktree of {into}"),
                dirty: format!("the worktree of {into} has uncommitted changes"),
            };

            check_head(git, &place, base).await?;

            fast_forward(git, &place, old, commit).await
        }
        None => Err(MergeRefusal::CheckedOut(format!(
            "{base} is checked out in another worktree"
        ))),
    }
}

/// A work tree to fast-forward, with how the refusals name it.
struct Where<'p> {
    place: Place<'p>,
    name: String,
    dirty: String,
}

/// The work tree to fast-forward must have `base` checked out, as git sees it there: the
/// worktree list comes from files the agent can write.
async fn check_head(git: &Git<'_>, at: &Where<'_>, base: &str) -> Result<(), Failure> {
    let head = git
        .exec(
            at.place,
            git.empty(),
            words(&["symbolic-ref", "--quiet", "HEAD"]),
            GIT_LIMIT,
        )
        .await?;

    let found = head.stdout.trim();

    if head.status != 0 || found != format!("refs/heads/{base}") {
        return Err(Failure::failed(format!(
            "{} has {found:?} checked out, not {base}",
            at.name
        )));
    }

    Ok(())
}

/// `.dune-worktrees/<project>/<into>`: how the worktree of `into` ends, wherever git shows it.
fn into_tail(paths: &RepoPaths, into: &str) -> PathBuf {
    let project = paths.worktrees.file_name().unwrap_or_default();

    Path::new(WORKTREES_DIR).join(project).join(into)
}

/// A clean check of the tracked files (with the attributes of `old`, which is checked out
/// there), then `merge --ff-only <commit>` with the attributes of `commit`.
async fn fast_forward(
    git: &Git<'_>,
    at: &Where<'_>,
    old: &str,
    commit: &str,
) -> Result<(), MergeRefusal> {
    let now = git.tree_attrs(old).await?;
    let args = [
        "status",
        "--porcelain",
        "--untracked-files=no",
        "--ignore-submodules=all",
    ];
    let status = git
        .exec(at.place, &now, words(&args), GIT_LIMIT)
        .await?
        .check()?;

    if !status.stdout.trim().is_empty() {
        return Err(MergeRefusal::Dirty(at.dirty.clone()));
    }

    let next = git.tree_attrs(commit).await?;
    let args = [
        "merge",
        "--ff-only",
        "--quiet",
        "--no-stat",
        "--no-verify-signatures",
        commit,
    ];
    let merged = git
        .exec(at.place, &next, words(&args), CHECKOUT_LIMIT)
        .await?;

    if merged.status == 0 {
        return Ok(());
    }

    let said = |lines: [&str; 2]| lines.iter().any(|line| merged.stderr_tail.contains(line));

    if said(UNTRACKED_IN_THE_WAY) {
        return Err(MergeRefusal::Dirty(format!(
            "untracked files in {} would be overwritten by the merge",
            at.name
        )));
    }

    if said(CHANGES_IN_THE_WAY) {
        return Err(MergeRefusal::Dirty(at.dirty.clone()));
    }

    Err(Failure::failed(merged.stderr_tail.trim().to_owned()).into())
}
