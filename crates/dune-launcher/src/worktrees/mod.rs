//! Worktree sessions: each lives at `<root>/.dune-worktrees/<project>/<session>`, on the branch
//! `dune/<session>`, made with `git worktree add --relative-paths` so its links hold both on the
//! host and in a sandbox. Its folder is outside the project folder: a project-root session never
//! sees another session's tree.
//!
//! The logic here runs every git step through a [`GitRun`]: the launcher's runs git as the agent
//! inside the project's sandbox ([`LauncherGit`]); the daemon's direct spawner (dev only) runs
//! the same steps unsandboxed. Either way the guard of [`guard`] applies.

use std::ffi::OsString;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::Duration;

use crate::policy::{check_branch, check_session_id, worktree_branch};
use crate::sandboxed::{Failure, Output};

mod guard;
mod merge;
mod parse;
pub mod requests;
mod runner;

use guard::{GIT_LIMIT, Git};

pub(crate) use guard::words;

pub use merge::{MergeRefusal, merge};
pub use runner::LauncherGit;

/// The longest a checkout (a worktree add or a fast-forward) may take.
const CHECKOUT_LIMIT: Duration = Duration::from_secs(600);

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Runs git on one project repo.
pub trait GitRun: Send + Sync {
    /// `git <GIT_BASE_ARGS> <args>` from the repo's folder (`RepoPaths::repo`), with any exit
    /// status, for up to `limit`.
    fn git<'a>(
        &'a self,
        args: Vec<OsString>,
        limit: Duration,
    ) -> BoxFuture<'a, Result<Output, Failure>>;

    /// Makes `<root>/.dune-worktrees/<project>` (and `<root>/.dune-worktrees`) exist, as plain
    /// folders, before anything binds them.
    fn prepare<'a>(&'a self) -> BoxFuture<'a, Result<(), Failure>>;

    /// The text of the repo's `.git/info/attributes` (empty when missing), read without running
    /// anything the repo controls and without following a symlink.
    fn info_attributes<'a>(&'a self) -> BoxFuture<'a, Result<String, Failure>>;

    /// Removes what is left of the worktree folder of `session`, never following a symlink.
    fn remove_leftovers<'a>(&'a self, session: &'a str) -> BoxFuture<'a, Result<(), Failure>>;
}

/// The paths of a repo as its [`GitRun`] sees them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoPaths {
    /// The project folder.
    pub repo: PathBuf,
    /// The project's folder of worktrees, one per session.
    pub worktrees: PathBuf,
}

impl RepoPaths {
    /// The worktree of `session`.
    pub fn worktree(&self, session: &str) -> PathBuf {
        self.worktrees.join(session)
    }
}

fn check_names(session: &str, base: &str) -> Result<(), Failure> {
    check_session_id(session).map_err(|error| Failure::bad_request(error.0))?;
    check_branch(base).map_err(|error| Failure::bad_request(error.0))
}

/// `git rev-parse --verify --quiet <rev>`: its object id, or `None` when it does not resolve.
async fn resolve(git: &Git<'_>, rev: &str) -> Result<Option<String>, Failure> {
    let found = git
        .run(words(&["rev-parse", "--verify", "--quiet", rev]), GIT_LIMIT)
        .await?;

    Ok((found.status == 0).then(|| found.stdout.trim().to_owned()))
}

/// Makes the worktree of `session` on a new branch `dune/<session>` from `base`; the branch.
pub async fn create(
    run: &dyn GitRun,
    paths: &RepoPaths,
    session: &str,
    base: &str,
) -> Result<String, Failure> {
    check_names(session, base)?;

    let git = Git::open(run).await?;

    if resolve(&git, &format!("refs/heads/{base}^{{commit}}"))
        .await?
        .is_none()
    {
        return Err(Failure::bad_request(format!("unknown base {base}")));
    }

    let branch = worktree_branch(session);
    let mut add = words(&[
        "worktree",
        "add",
        "--quiet",
        "--relative-paths",
        "-b",
        &branch,
    ]);

    add.push(paths.worktree(session).into());
    add.push(format!("refs/heads/{base}").into());

    let added = git.run(add, CHECKOUT_LIMIT).await?;

    if added.status != 0 {
        return Err(Failure::failed(added.stderr_tail.trim().to_owned()));
    }

    Ok(branch)
}

/// Removes the worktree of `session` and its leftovers, then its branch when `base` has it all.
/// Whether the branch was kept: an unmerged branch (or one whose base is gone) keeps the work.
pub async fn remove(
    run: &dyn GitRun,
    paths: &RepoPaths,
    session: &str,
    base: &str,
) -> Result<bool, Failure> {
    check_names(session, base)?;

    let git = Git::open(run).await?;
    let mut remove = words(&["worktree", "remove", "--force", "--force"]);

    remove.push(paths.worktree(session).into());

    // A worktree that is gone already is no error; whatever is left goes below.
    git.run(remove, GIT_LIMIT).await?;
    git.runner().remove_leftovers(session).await?;
    git.ok(words(&["worktree", "prune"]), GIT_LIMIT).await?;

    let branch = worktree_branch(session);

    if resolve(&git, &format!("refs/heads/{branch}"))
        .await?
        .is_none()
    {
        return Ok(false);
    }

    let merged = git
        .run(
            words(&[
                "merge-base",
                "--is-ancestor",
                &format!("refs/heads/{branch}"),
                &format!("refs/heads/{base}"),
            ]),
            GIT_LIMIT,
        )
        .await?;

    if merged.status != 0 {
        return Ok(true);
    }

    git.ok(words(&["branch", "--quiet", "-D", &branch]), GIT_LIMIT)
        .await?;

    Ok(false)
}
