//! Git for the worktree code, with every program the repo could name turned off.
//!
//! [`GIT_BASE_ARGS`](crate::sandboxed::GIT_BASE_ARGS) turns off hooks, fsmonitor, signing and the
//! attributes files outside the repo. What is left are the filter, merge and diff drivers that
//! the repo's attributes name and its config defines: git has no switch for the repo's own config
//! (`GIT_CONFIG_NOSYSTEM` and `GIT_CONFIG_GLOBAL` leave it in place), so the names are made
//! harmless instead:
//! - `attr.tree` is the empty tree, so the attribute files in the work tree and the index are
//!   never read (the checkout then skips their conversions too);
//! - the one attributes file left, `$GIT_COMMON_DIR/info/attributes`, is read first, and every
//!   driver it names gets an empty command on the command line, which outranks any config.

use std::ffi::OsString;
use std::time::Duration;

use super::GitRun;
use super::parse::{Drivers, common_dir_and_format, driver_names, empty_tree};
use crate::sandboxed::{Failure, Output};

/// The longest a quick git step may take.
pub const GIT_LIMIT: Duration = Duration::from_secs(120);

/// Owned words for a git command line.
pub fn words(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

/// A [`GitRun`] whose every command gets the guard options first.
pub struct Git<'a> {
    run: &'a dyn GitRun,
    guard: Vec<OsString>,
}

impl<'a> Git<'a> {
    /// Prepares the runner, checks the repo's layout and reads the drivers to turn off.
    pub async fn open(run: &'a dyn GitRun) -> Result<Self, Failure> {
        run.prepare().await?;

        let found = run
            .git(
                words(&["rev-parse", "--git-common-dir", "--show-object-format"]),
                GIT_LIMIT,
            )
            .await?
            .check()?;

        let (common, format) = common_dir_and_format(&found.stdout)
            .ok_or_else(|| Failure::failed("git rev-parse gave no git dir"))?;

        if common != ".git" {
            return Err(Failure::failed(format!(
                "the repo's git dir is {common:?}, not its .git folder"
            )));
        }

        let tree = empty_tree(format)
            .ok_or_else(|| Failure::failed(format!("unknown object format {format:?}")))?;
        let drivers = driver_names(&run.info_attributes().await?).map_err(Failure::failed)?;

        Ok(Self {
            run,
            guard: guard_args(tree, &drivers),
        })
    }

    /// `git <guard> <args>`, with any exit status.
    pub async fn run(&self, args: Vec<OsString>, limit: Duration) -> Result<Output, Failure> {
        let mut argv = self.guard.clone();

        argv.extend(args);

        self.run.git(argv, limit).await
    }

    /// Like [`Git::run`], with a non-zero status as a failure.
    pub async fn ok(&self, args: Vec<OsString>, limit: Duration) -> Result<Output, Failure> {
        self.run(args, limit).await?.check()
    }

    pub fn runner(&self) -> &'a dyn GitRun {
        self.run
    }
}

/// `-c attr.tree=<empty tree>`, then an empty command for every driver in `drivers`.
fn guard_args(tree: &str, drivers: &Drivers) -> Vec<OsString> {
    let mut settings = vec![format!("attr.tree={tree}")];

    for name in &drivers.filter {
        for key in ["clean", "smudge", "process"] {
            settings.push(format!("filter.{name}.{key}="));
        }

        settings.push(format!("filter.{name}.required=false"));
    }

    for name in &drivers.merge {
        settings.push(format!("merge.{name}.driver="));
    }

    for name in &drivers.diff {
        settings.push(format!("diff.{name}.textconv="));
        settings.push(format!("diff.{name}.command="));
    }

    settings
        .into_iter()
        .flat_map(|setting| [OsString::from("-c"), OsString::from(setting)])
        .collect()
}
