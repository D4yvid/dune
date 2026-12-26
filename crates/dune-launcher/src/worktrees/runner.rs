//! The launcher's [`GitRun`]: git as the agent user inside the project's bubblewrap sandbox,
//! which shows the project folder and its worktrees folder and nothing else of the projects.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use super::{BoxFuture, Entry, GitRun, RepoPaths};
use crate::Context;
use crate::fsdirs::read_small;
use crate::fsremove::remove_tree;
use crate::policy::{WORKTREES_DIR, project_dir, project_worktrees};
use crate::projects::agent_command;
use crate::sandbox::{SANDBOX_WORKTREES, SandboxSpec, sandbox_work_dir};
use crate::sandboxed::{Failure, GIT_BASE_ARGS, Output, repo_spec, run_command, run_sandboxed};

/// No config or attributes from outside the repo (neither file is the agent's: the sandbox home
/// is a fresh tmpfs; they go for defence in depth), no lazy fetch of a missing object from a
/// promisor remote the repo's config names (git 2.44+), and no `refs/replace/` swap of the
/// objects git reads (an agent could write one between the attribute pre-read and a checkout).
pub const GIT_ENV: [(&str, &str); 5] = [
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_ATTR_NOSYSTEM", "1"),
    ("GIT_NO_LAZY_FETCH", "1"),
    ("GIT_NO_REPLACE_OBJECTS", "1"),
];

/// The longest `info/attributes` read.
const ATTRIBUTES_BYTES: usize = 64 << 10;
const MKDIR_LIMIT: Duration = Duration::from_secs(60);

/// Git on one project, as the agent, in the project's sandbox.
pub struct LauncherGit<'c> {
    ctx: &'c Context,
    name: String,
    /// The canonical project folder.
    source: PathBuf,
    /// The project's worktrees folder on the host; `None` for a project's first commands.
    worktrees: Option<PathBuf>,
    spec: SandboxSpec,
}

impl<'c> LauncherGit<'c> {
    /// Git on project `project`, with its worktrees folder bound.
    pub fn new(ctx: &'c Context, project: &str) -> Result<Self, Failure> {
        let source = project_dir(&ctx.projects_root, project)
            .map_err(|error| Failure::bad_request(error.0))?;
        let worktrees = source
            .parent()
            .map(|root| root.join(WORKTREES_DIR).join(project));

        Ok(Self::build(ctx, project, source, worktrees))
    }

    /// Git in the folder `source` of project `name` that the agent has just made: no worktrees.
    pub fn fresh(ctx: &'c Context, name: &str, source: PathBuf) -> Self {
        Self::build(ctx, name, source, None)
    }

    fn build(ctx: &'c Context, name: &str, source: PathBuf, worktrees: Option<PathBuf>) -> Self {
        let mut spec = repo_spec(ctx, source.clone(), name, worktrees.clone());

        spec.setenv
            .extend(GIT_ENV.map(|(key, value)| (key.to_owned(), OsString::from(value))));

        Self {
            ctx,
            name: name.to_owned(),
            source,
            worktrees,
            spec,
        }
    }

    /// The paths as the sandbox shows them.
    pub fn paths(&self) -> RepoPaths {
        RepoPaths {
            repo: sandbox_work_dir(Some(&self.name)),
            worktrees: PathBuf::from(SANDBOX_WORKTREES).join(&self.name),
        }
    }

    pub fn spec(&self) -> &SandboxSpec {
        &self.spec
    }

    /// `mkdir -p` as the agent, outside the sandbox (as the clone makes its folder), then the
    /// check that the result is the plain folder the sandbox will bind.
    async fn make_worktrees(&self, folder: &PathBuf) -> Result<(), Failure> {
        let mkdir = [
            OsString::from("mkdir"),
            "-p".into(),
            "--".into(),
            folder.into(),
        ];

        run_command(self.ctx, &agent_command(self.ctx, &mkdir), MKDIR_LIMIT)
            .await
            .and_then(Output::check)?;

        let found = project_worktrees(&self.ctx.projects_root, &self.name)
            .map_err(|error| Failure::failed(error.0))?;

        if &found != folder {
            return Err(Failure::failed(format!(
                "{} is not the worktrees folder of {}",
                found.display(),
                self.name
            )));
        }

        Ok(())
    }
}

impl GitRun for LauncherGit<'_> {
    fn git<'a>(
        &'a self,
        args: Vec<OsString>,
        env: Vec<(String, OsString)>,
        limit: Duration,
    ) -> BoxFuture<'a, Result<Output, Failure>> {
        Box::pin(async move {
            let mut argv = vec![OsString::from(&self.ctx.git)];
            let mut spec = self.spec.clone();

            argv.extend(GIT_BASE_ARGS.map(OsString::from));
            argv.extend(args);
            spec.setenv.extend(env);

            run_sandboxed(self.ctx, &spec, &argv, limit).await
        })
    }

    fn prepare<'a>(&'a self) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            match &self.worktrees {
                Some(folder) => self.make_worktrees(folder).await,
                None => Ok(()),
            }
        })
    }

    fn info_attributes<'a>(&'a self) -> BoxFuture<'a, Result<String, Failure>> {
        Box::pin(async move {
            read_small(
                &self.source,
                &[".git", "info"],
                "attributes",
                ATTRIBUTES_BYTES,
            )
            .map(Option::unwrap_or_default)
            .map_err(|error| {
                Failure::failed(format!("cannot read the repo's info/attributes: {error}"))
            })
        })
    }

    fn worktree_entry<'a>(&'a self, session: &'a str) -> BoxFuture<'a, Result<Entry, Failure>> {
        let path = self
            .ctx
            .projects_root
            .join(WORKTREES_DIR)
            .join(&self.name)
            .join(session);

        Box::pin(async move {
            match path.symlink_metadata() {
                Ok(meta) if meta.file_type().is_dir() => Ok(Entry::Folder),
                Ok(_) => Ok(Entry::Other),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Entry::Missing),
                Err(error) => Err(Failure::failed(format!(
                    "cannot inspect the worktree of {session}: {error}"
                ))),
            }
        })
    }

    fn remove_leftovers<'a>(&'a self, session: &'a str) -> BoxFuture<'a, Result<(), Failure>> {
        let root = self.ctx.projects_root.clone();
        let name = self.name.clone();
        let session = session.to_owned();

        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                remove_tree(&root, &[WORKTREES_DIR, &name], &session)
            })
            .await
            .map_err(|error| Failure::failed(error.to_string()))?
            .map_err(|error| Failure::failed(format!("cannot remove the worktree: {error}")))
        })
    }
}
