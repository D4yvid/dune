//! The launcher requests `create_worktree` and `merge_worktree`.

use super::{LauncherGit, MergeRefusal, create, merge};
use crate::Context;
use crate::protocol::{ErrorCode, Reply};

/// Makes the worktree of `session` in `project` from `base`.
pub async fn create_worktree(ctx: &Context, project: &str, session: &str, base: &str) -> Reply {
    let run = match LauncherGit::new(ctx, project) {
        Ok(run) => run,
        Err(failure) => return failure.reply("git worktree add"),
    };

    let paths = run.paths();

    match create(&run, &paths, session, base).await {
        Ok(created) => Reply::Worktree {
            workdir: paths.worktree(session),
            branch: created.branch,
            warnings: created.warnings,
        },
        Err(failure) => failure.reply("git worktree add"),
    }
}

/// Merges the branch of `session` into `base`; a refusal is a `conflict` with its reason.
pub async fn merge_worktree(
    ctx: &Context,
    project: &str,
    session: &str,
    base: &str,
    into: Option<&str>,
) -> Reply {
    let run = match LauncherGit::new(ctx, project) {
        Ok(run) => run,
        Err(failure) => return failure.reply("the merge"),
    };

    match merge(&run, &run.paths(), session, base, into).await {
        Ok(outcome) => Reply::Merged(outcome),
        Err(MergeRefusal::Dirty(reason) | MergeRefusal::CheckedOut(reason)) => {
            Reply::error(ErrorCode::Conflict, reason)
        }
        Err(MergeRefusal::Failed(failure)) => failure.reply("the merge"),
    }
}
