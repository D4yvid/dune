//! The `work_sync` tool.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::Path;
use std::process::Command;

use dune_mcp::{ToolContext, work_sync_with};
use serde_json::json;
use support::{call, context, write};

fn git(dir: &Path, home: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(dir)
        .env("HOME", home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .unwrap();

    assert!(output.status.success(), "git {args:?}: {output:?}");

    String::from_utf8(output.stdout).unwrap()
}

/// A repo on `main` with one commit and a `work` branch checked out.
struct Repo {
    dir: tempfile::TempDir,
    home: tempfile::TempDir,
}

impl Repo {
    fn new() -> Self {
        let repo = Self {
            dir: tempfile::tempdir().unwrap(),
            home: tempfile::tempdir().unwrap(),
        };

        git(repo.path(), repo.home.path(), &["init", "-q"]);
        write(repo.path(), "shared.txt", "one\n");
        repo.commit("first");
        git(
            repo.path(),
            repo.home.path(),
            &["checkout", "-q", "-b", "work"],
        );

        repo
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn commit(&self, message: &str) {
        git(self.path(), self.home.path(), &["add", "-A"]);
        git(
            self.path(),
            self.home.path(),
            &["commit", "-q", "-m", message],
        );
    }

    fn on(&self, branch: &str, file: &str, content: &str, message: &str) {
        git(self.path(), self.home.path(), &["checkout", "-q", branch]);
        write(self.path(), file, content);
        self.commit(message);
    }

    fn context(&self, base: Option<&str>) -> ToolContext {
        ToolContext {
            base: base.map(str::to_owned),
            ..context(self.path())
        }
    }
}

fn sync(repo: &Repo, base: Option<&str>) -> (bool, String) {
    call(repo.context(base), "work_sync", json!({}))
}

#[test]
fn work_sync_merges_the_base_into_the_worktree() {
    let repo = Repo::new();

    repo.on("main", "from_main.txt", "m\n", "main moves");
    git(repo.path(), repo.home.path(), &["checkout", "-q", "work"]);
    let (error, text) = sync(&repo, Some("main"));

    assert!(!error, "{text}");
    assert_eq!(text, "merged main into the worktree");
    assert!(repo.path().join("from_main.txt").exists());

    let (_, again) = sync(&repo, Some("main"));

    assert_eq!(again, "already up to date");
}

#[test]
fn work_sync_makes_a_merge_commit_when_both_sides_moved() {
    let repo = Repo::new();

    repo.on("main", "from_main.txt", "m\n", "main moves");
    repo.on("work", "from_work.txt", "w\n", "work moves");
    let (error, text) = sync(&repo, Some("main"));

    assert!(!error, "{text}");
    let log = git(
        repo.path(),
        repo.home.path(),
        &["log", "-1", "--format=%p|%an <%ae>"],
    );

    let (parents, author) = log.trim().split_once('|').unwrap();

    // The tool carries its own identity, so it needs none from the environment.
    assert_eq!(parents.split_whitespace().count(), 2, "{log}");
    assert_eq!(author, "dune <dune@localhost>");
}

#[test]
fn work_sync_reports_conflicted_files() {
    let repo = Repo::new();

    repo.on("main", "shared.txt", "main\n", "main edits");
    repo.on("work", "shared.txt", "work\n", "work edits");
    let (error, text) = sync(&repo, Some("main"));

    assert!(error);
    assert_eq!(
        text,
        "conflicts in: shared.txt; resolve them in your worktree, then commit"
    );
}

#[test]
fn work_sync_without_a_base_says_there_is_no_worktree() {
    let repo = Repo::new();
    let (error, text) = sync(&repo, None);

    assert!(error);
    assert_eq!(text, "this session has no worktree");
}

fn marker_repo(repo: &Repo) -> std::path::PathBuf {
    repo.on("main", "from_main.txt", "m\n", "main moves");
    git(repo.path(), repo.home.path(), &["checkout", "-q", "work"]);

    repo.home.path().join("marker")
}

fn script(path: &Path, marker: &Path) {
    use std::os::unix::fs::PermissionsExt;

    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\ntouch {}\n", marker.display())).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn work_sync_runs_no_default_hook_and_no_configured_hook() {
    let repo = Repo::new();
    let marker = marker_repo(&repo);

    script(&repo.path().join(".git/hooks/post-merge"), &marker);
    git(
        repo.path(),
        repo.home.path(),
        &[
            "config",
            "hook.post-merge.command",
            &format!("touch {}", marker.display()),
        ],
    );
    let (error, text) = sync(&repo, Some("main"));

    assert!(!error, "{text}");
    assert!(!marker.exists(), "a hook ran");
}

#[test]
fn work_sync_ignores_a_hooks_path_the_agent_set() {
    let repo = Repo::new();
    let marker = marker_repo(&repo);

    script(&repo.path().join(".githooks/post-merge"), &marker);
    git(
        repo.path(),
        repo.home.path(),
        &["config", "core.hooksPath", ".githooks"],
    );
    let (error, text) = sync(&repo, Some("main"));

    assert!(!error, "{text}");
    assert!(!marker.exists(), "a hook ran");
}

#[test]
fn up_to_date_is_not_read_from_translated_output() {
    let repo = Repo::new();
    let lent = [
        ("LANG".into(), "pt_BR.UTF-8".into()),
        ("PATH".into(), std::env::var_os("PATH").unwrap()),
    ];

    repo.on("main", "from_main.txt", "m\n", "main moves");
    git(repo.path(), repo.home.path(), &["checkout", "-q", "work"]);
    let first = work_sync_with(repo.path(), Some("main"), &lent).unwrap();
    let again = work_sync_with(repo.path(), Some("main"), &lent).unwrap();

    assert_eq!(first, "merged main into the worktree");
    assert_eq!(again, "already up to date");
}
