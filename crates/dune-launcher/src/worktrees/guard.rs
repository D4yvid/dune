//! Git for the worktree code, with every program the repo could name turned off and every git
//! dir and work tree chosen by dune, never discovered.
//!
//! [`GIT_BASE_ARGS`](crate::sandboxed::GIT_BASE_ARGS) turns off hooks, fsmonitor, signing and the
//! attributes files outside the repo. What is left are the filter, merge and diff drivers that
//! the repo's attributes name and its config defines: git has no switch for the repo's own config
//! (`GIT_CONFIG_NOSYSTEM` and `GIT_CONFIG_GLOBAL` leave it in place), so the names are made
//! harmless instead:
//! - `GIT_ATTR_SOURCE` is a tree dune read first (the empty tree, or the commit a checkout
//!   writes, whose `.gitattributes` blobs are immutable), so the work tree's and the index's
//!   attribute files are never read, and every driver the tree names gets an empty command.
//!   Unlike `attr.tree`, which git ignores when it does not resolve (and then reads the work
//!   tree), a bad `GIT_ATTR_SOURCE` is fatal, and child gits inherit it;
//! - the one attributes file left, `$GIT_COMMON_DIR/info/attributes`, is read first too, and
//!   every driver it names gets an empty command;
//! - `merge.default=text`, since a path no attribute names falls back to `merge.default`;
//! - `protocol.allow=never` (and `GIT_NO_LAZY_FETCH=1` from the runner), so a partial clone's
//!   promisor remote is never fetched from, which would run the transport the config names.
//!
//! An empty command on the command line outranks any config. Each command gets `--git-dir`
//! (and `--work-tree`, and `GIT_COMMON_DIR` for a worktree), so neither a `.git` file the agent
//! rewrote nor a `core.worktree` it set moves git elsewhere.

use std::ffi::OsString;
use std::time::Duration;

use super::parse::{Drivers, driver_names, empty_tree};
use super::{GitRun, RepoPaths};
use crate::sandboxed::{Failure, Output};

/// The longest a quick git step may take.
pub const GIT_LIMIT: Duration = Duration::from_secs(120);

/// Owned words for a git command line.
pub fn words(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

/// Where a command runs.
#[derive(Clone, Copy, Debug)]
pub enum Place<'p> {
    /// The repo, with no work tree.
    Repo,
    /// The project folder, the main work tree.
    Project,
    /// The worktree of a session.
    Worktree(&'p str),
}

/// The attributes a command reads: those of `tree`, whose drivers are `drivers`.
#[derive(Clone, Debug)]
pub struct Attrs {
    pub tree: String,
    pub drivers: Drivers,
}

/// A [`GitRun`] whose every command gets the guard options first.
pub struct Git<'a> {
    run: &'a dyn GitRun,
    paths: RepoPaths,
    empty: Attrs,
    /// The drivers `info/attributes` names.
    info: Drivers,
}

impl<'a> Git<'a> {
    /// Prepares the runner and reads the object format and the drivers of `info/attributes`.
    pub async fn open(run: &'a dyn GitRun, paths: &RepoPaths) -> Result<Self, Failure> {
        run.prepare().await?;

        let mut argv = place_args(paths, Place::Repo).0;

        argv.extend(words(&["rev-parse", "--show-object-format"]));

        let found = run.git(argv, Vec::new(), GIT_LIMIT).await?.check()?;
        let format = found.stdout.trim();
        let tree = empty_tree(format)
            .ok_or_else(|| Failure::failed(format!("unknown object format {format:?}")))?;
        let info = driver_names(&run.info_attributes().await?).map_err(Failure::failed)?;

        Ok(Self {
            run,
            paths: paths.clone(),
            empty: Attrs {
                tree: tree.to_owned(),
                drivers: Drivers::default(),
            },
            info,
        })
    }

    /// `git <guard> <place> <args>` with the attributes of `attrs`, with any exit status.
    pub async fn exec(
        &self,
        place: Place<'_>,
        attrs: &Attrs,
        args: Vec<OsString>,
        limit: Duration,
    ) -> Result<Output, Failure> {
        let (mut argv, mut env) = place_args(&self.paths, place);
        let mut command = guard_args(&[&self.info, &attrs.drivers]);

        env.push(("GIT_ATTR_SOURCE".to_owned(), OsString::from(&attrs.tree)));

        command.append(&mut argv);
        command.extend(args);

        self.run.git(command, env, limit).await
    }

    /// In the repo, with no attributes.
    pub async fn run(&self, args: Vec<OsString>, limit: Duration) -> Result<Output, Failure> {
        self.exec(Place::Repo, &self.empty, args, limit).await
    }

    /// Like [`Git::run`], with a non-zero status as a failure.
    pub async fn ok(&self, args: Vec<OsString>, limit: Duration) -> Result<Output, Failure> {
        self.run(args, limit).await?.check()
    }

    pub fn empty(&self) -> &Attrs {
        &self.empty
    }

    /// Whether `attrs` or `info/attributes` name the LFS filter, which never runs here.
    pub fn names_lfs(&self, attrs: &Attrs) -> bool {
        attrs.drivers.filter.contains("lfs") || self.info.filter.contains("lfs")
    }

    pub fn runner(&self) -> &'a dyn GitRun {
        self.run
    }

    pub fn paths(&self) -> &RepoPaths {
        &self.paths
    }
}

/// The warning a checkout with LFS files gets.
pub const LFS_WARNING: &str =
    "files tracked with Git LFS are checked out as LFS pointers: git-lfs does not run here";

/// `--git-dir` (and `--work-tree`) for `place`, and the variables it needs.
fn place_args(paths: &RepoPaths, place: Place<'_>) -> (Vec<OsString>, Vec<(String, OsString)>) {
    let git_dir = paths.repo.join(".git");
    let flag = |name: &str, value: &std::path::Path| [OsString::from(name), value.into()];

    match place {
        Place::Repo => (flag("--git-dir", &git_dir).into(), Vec::new()),
        Place::Project => {
            let mut argv: Vec<OsString> = flag("--git-dir", &git_dir).into();

            argv.extend(flag("--work-tree", &paths.repo));

            (argv, Vec::new())
        }
        Place::Worktree(session) => {
            let mut argv: Vec<OsString> =
                flag("--git-dir", &git_dir.join("worktrees").join(session)).into();

            argv.extend(flag("--work-tree", &paths.worktree(session)));

            (argv, vec![("GIT_COMMON_DIR".to_owned(), git_dir.into())])
        }
    }
}

/// `-c merge.default=text -c protocol.allow=never`, then an empty command for every driver.
fn guard_args(drivers: &[&Drivers]) -> Vec<OsString> {
    let mut settings = vec![
        "merge.default=text".to_owned(),
        "protocol.allow=never".to_owned(),
    ];

    for set in drivers {
        for name in &set.filter {
            for key in ["clean", "smudge", "process"] {
                settings.push(format!("filter.{name}.{key}="));
            }

            settings.push(format!("filter.{name}.required=false"));
        }

        for name in &set.merge {
            settings.push(format!("merge.{name}.driver="));
        }

        for name in &set.diff {
            settings.push(format!("diff.{name}.textconv="));
            settings.push(format!("diff.{name}.command="));
        }
    }

    settings
        .into_iter()
        .flat_map(|setting| [OsString::from("-c"), OsString::from(setting)])
        .collect()
}
