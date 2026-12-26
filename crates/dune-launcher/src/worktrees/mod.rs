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

mod advance;
mod attrs;
mod guard;
mod merge;
mod parse;
pub mod requests;
mod runner;

pub use guard::GIT_LIMIT;
use guard::{Git, LFS_WARNING, Place};

pub(crate) use guard::words;

pub use merge::{MergeRefusal, merge};
pub use runner::{GIT_ENV, LauncherGit};

/// The longest a checkout (a worktree add or a fast-forward) may take.
pub const CHECKOUT_LIMIT: Duration = Duration::from_secs(600);

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Runs git on one project repo. A runner:
/// - puts [`GIT_BASE_ARGS`](crate::sandboxed::GIT_BASE_ARGS) before every command's arguments;
/// - runs git from the repo's folder (`RepoPaths::repo`), with the variables of `GIT_ENV`
///   (`GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_ATTR_NOSYSTEM=1`,
///   `GIT_NO_LAZY_FETCH=1`, `GIT_NO_REPLACE_OBJECTS=1`) and those
///   each command passes, and no other git variable of its own environment;
/// - reads the repo's files itself (never through a program the repo names), without
///   following a symlink.
pub trait GitRun: Send + Sync {
    /// `git <GIT_BASE_ARGS> <args>` with `env` set, with any exit status, for up to `limit`.
    fn git<'a>(
        &'a self,
        args: Vec<OsString>,
        env: Vec<(String, OsString)>,
        limit: Duration,
    ) -> BoxFuture<'a, Result<Output, Failure>>;

    /// Makes `<root>/.dune-worktrees/<project>` (and `<root>/.dune-worktrees`) exist, as plain
    /// folders, before anything binds them.
    fn prepare<'a>(&'a self) -> BoxFuture<'a, Result<(), Failure>>;

    /// The text of the repo's `.git/info/attributes` (empty when missing).
    fn info_attributes<'a>(&'a self) -> BoxFuture<'a, Result<String, Failure>>;

    /// What is at the worktree path of `session`, not following a symlink.
    fn worktree_entry<'a>(&'a self, session: &'a str) -> BoxFuture<'a, Result<Entry, Failure>>;

    /// Removes what is left of the worktree folder of `session`, never following a symlink.
    fn remove_leftovers<'a>(&'a self, session: &'a str) -> BoxFuture<'a, Result<(), Failure>>;
}

/// What a path is, without following a symlink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Missing,
    Folder,
    /// A symlink, a file or anything else that is not a folder.
    Other,
}

/// A new worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Created {
    pub branch: String,
    /// What the owner should know about the checkout (LFS pointers).
    pub warnings: Vec<String>,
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

/// Makes the worktree of `session` on a new branch `dune/<session>` from `base`.
pub async fn create(
    run: &dyn GitRun,
    paths: &RepoPaths,
    session: &str,
    base: &str,
) -> Result<Created, Failure> {
    check_names(session, base)?;

    let git = Git::open(run, paths).await?;
    let start = resolve(&git, &format!("refs/heads/{base}^{{commit}}"))
        .await?
        .ok_or_else(|| Failure::bad_request(format!("unknown base {base}")))?;
    let attrs = git.tree_attrs(&start).await?;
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
    add.push(start.into());

    let added = git.exec(Place::Repo, &attrs, add, CHECKOUT_LIMIT).await?;

    if added.status != 0 {
        return Err(Failure::failed(added.stderr_tail.trim().to_owned()));
    }

    let warnings = git
        .names_lfs(&attrs)
        .then(|| LFS_WARNING.to_owned())
        .into_iter()
        .collect();

    Ok(Created { branch, warnings })
}

/// Removes the worktree of `session` and its leftovers, then its branch when `base` has it all.
/// Whether the branch was kept: an unmerged branch (or one whose base is gone) keeps the work.
/// A symlink in the worktree's place is removed itself; git never works through it.
pub async fn remove(
    run: &dyn GitRun,
    paths: &RepoPaths,
    session: &str,
    base: &str,
) -> Result<bool, Failure> {
    check_names(session, base)?;

    let git = Git::open(run, paths).await?;

    if run.worktree_entry(session).await? == Entry::Folder {
        let mut remove = words(&["worktree", "remove", "--force", "--force"]);

        remove.push(paths.worktree(session).into());

        // A worktree git does not know is no error; whatever is left goes below.
        git.run(remove, GIT_LIMIT).await?;
    }

    run.remove_leftovers(session).await?;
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
