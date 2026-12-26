//! The direct spawner's [`GitRun`]: git on host paths, unsandboxed, as the daemon's own user.
//! That is acceptable only because the direct spawner is dev only (`--unsandboxed-agents`,
//! which already runs the agents unsandboxed). It honours the same runner contract as the
//! launcher's: `GIT_BASE_ARGS` first, the `GIT_ENV` variables and no other git variable of the
//! daemon's own environment, the repo's files read without following a symlink.
//!
//! The worktree code builds `--git-dir` and `--work-tree` from the [`RepoPaths`]; here they are
//! host paths (`<root>/<project>`, `<root>/.dune-worktrees/<project>`), where the launcher's
//! runner shows sandbox paths (`/work/<project>`, `/work/.dune-worktrees/<project>`).

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use dune_launcher::policy::{WORKTREES_DIR, project_dir, project_worktrees};
use dune_launcher::sandboxed::{Failure, GIT_BASE_ARGS, Output, run_child};
use dune_launcher::worktrees::{BoxFuture, Entry, GIT_ENV, GitRun, RepoPaths};
use dune_launcher::{read_small, remove_tree};

use super::direct_run::lent_env;

/// The longest `info/attributes` read.
const ATTRIBUTES_BYTES: usize = 64 << 10;

/// Git on one project of the direct spawner.
#[derive(Clone, Debug)]
pub struct DirectGit {
    git: OsString,
    root: PathBuf,
    name: String,
    paths: RepoPaths,
}

impl DirectGit {
    /// Git on project `name` under the projects root `root`; the project folder must exist.
    pub fn new(git: &OsStr, root: &Path, name: &str) -> Result<Self, Failure> {
        let repo = project_dir(root, name).map_err(|error| Failure::bad_request(error.0))?;
        let worktrees = repo
            .parent()
            .map(|parent| parent.join(WORKTREES_DIR).join(name))
            .ok_or_else(|| Failure::failed("the project folder has no parent"))?;

        Ok(Self {
            git: git.to_owned(),
            root: root.to_owned(),
            name: name.to_owned(),
            paths: RepoPaths { repo, worktrees },
        })
    }

    /// The host paths of the repo.
    pub fn paths(&self) -> &RepoPaths {
        &self.paths
    }
}

impl GitRun for DirectGit {
    fn git<'a>(
        &'a self,
        args: Vec<OsString>,
        env: Vec<(String, OsString)>,
        limit: Duration,
    ) -> BoxFuture<'a, Result<Output, Failure>> {
        Box::pin(async move {
            let mut command = tokio::process::Command::new(&self.git);

            command
                .args(GIT_BASE_ARGS)
                .args(args)
                .env_clear()
                .envs(lent_env())
                .env("GIT_TERMINAL_PROMPT", "0")
                .envs(GIT_ENV)
                .envs(env)
                .current_dir(&self.paths.repo);

            run_child(command, limit).await
        })
    }

    fn prepare<'a>(&'a self) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            tokio::fs::create_dir_all(&self.paths.worktrees)
                .await
                .map_err(|error| {
                    Failure::failed(format!("cannot make the worktrees folder: {error}"))
                })?;

            // The folder must be the plain one the paths name, never a link elsewhere.
            let found = project_worktrees(&self.root, &self.name)
                .map_err(|error| Failure::failed(error.0))?;

            if found != self.paths.worktrees {
                return Err(Failure::failed(format!(
                    "{} is not the worktrees folder of {}",
                    found.display(),
                    self.name
                )));
            }

            Ok(())
        })
    }

    fn info_attributes<'a>(&'a self) -> BoxFuture<'a, Result<String, Failure>> {
        let repo = self.paths.repo.clone();

        Box::pin(async move {
            let read = tokio::task::spawn_blocking(move || {
                read_small(&repo, &[".git", "info"], "attributes", ATTRIBUTES_BYTES)
            })
            .await
            .map_err(|error| Failure::failed(error.to_string()))?;

            read.map(Option::unwrap_or_default).map_err(|error| {
                Failure::failed(format!("cannot read the repo's info/attributes: {error}"))
            })
        })
    }

    fn worktree_entry<'a>(&'a self, session: &'a str) -> BoxFuture<'a, Result<Entry, Failure>> {
        let path = self.paths.worktree(session);

        Box::pin(async move {
            match tokio::fs::symlink_metadata(&path).await {
                Ok(meta) if meta.file_type().is_dir() => Ok(Entry::Folder),
                Ok(_) => Ok(Entry::Other),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Entry::Missing),
                Err(error) => Err(Failure::failed(format!(
                    "cannot inspect the worktree of {session}: {error}"
                ))),
            }
        })
    }

    fn remove_leftovers<'a>(&'a self, session: &'a str) -> BoxFuture<'a, Result<(), Failure>> {
        let (root, name, session) = (self.root.clone(), self.name.clone(), session.to_owned());

        Box::pin(async move { remove_worktree_dir(root, name, session).await })
    }
}

/// Removes `<root>/.dune-worktrees/<project>/<session>` without following a symlink.
pub async fn remove_worktree_dir(
    root: PathBuf,
    project: String,
    session: String,
) -> Result<(), Failure> {
    tokio::task::spawn_blocking(move || remove_tree(&root, &[WORKTREES_DIR, &project], &session))
        .await
        .map_err(|error| Failure::failed(error.to_string()))?
        .map_err(|error| Failure::failed(format!("cannot remove the worktree: {error}")))
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args(args)
            .current_dir(dir)
            .status()
            .unwrap();

        assert!(status.success(), "git {args:?}");
    }

    /// The repo configures a hooks folder and a hook file; neither runs through `DirectGit`.
    #[tokio::test]
    async fn git_runs_with_hooks_off() {
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().unwrap();
        let repo = root.path().join("alpha");
        let proof = root.path().join("hook-ran");
        let hooks = root.path().join("hooks");

        std::fs::create_dir_all(&hooks).unwrap();
        git(root.path(), &["init", "-q", "alpha"]);
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "first"]);

        let script = format!("#!/bin/sh\ntouch {}\n", proof.display());

        for dir in [hooks.clone(), repo.join(".git/hooks")] {
            let hook = dir.join("reference-transaction");

            std::fs::write(&hook, &script).unwrap();
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        git(
            &repo,
            &["config", "core.hooksPath", hooks.to_str().unwrap()],
        );

        let run = DirectGit::new("git".as_ref(), root.path(), "alpha").unwrap();
        let args = ["--git-dir", ".git", "update-ref", "refs/heads/x", "HEAD"]
            .map(OsString::from)
            .to_vec();
        let done = run
            .git(args, Vec::new(), Duration::from_secs(30))
            .await
            .unwrap();

        assert_eq!(done.status, 0, "{}", done.stderr_tail);
        assert!(!proof.exists(), "a hook ran");
    }
}
