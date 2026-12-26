//! The direct spawner's session delete for worktree sessions: the worktree goes, a merged
//! branch with it, an unmerged one stays; the repo's own config never runs a program.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::Path;
use std::process::Command as Process;

use dune_daemon::agents::{DirectSpawner, Spawner};
use support::projects_env::direct;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Process::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();

    assert!(out.status.success(), "git {args:?}: {out:?}");

    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// A project with one commit and a worktree session on `dune/<session>`; its base branch.
async fn with_worktree(spawner: &DirectSpawner, root: &Path, session: &str) -> String {
    let repo = spawner.create_project("alpha").await.unwrap();

    std::fs::write(repo.join("a.txt"), "a").unwrap();
    git(&repo, &["add", "a.txt"]);
    git(&repo, &["commit", "-q", "-m", "first"]);

    let tree = root.join(".dune-worktrees/alpha");

    std::fs::create_dir_all(&tree).unwrap();

    let branch = format!("dune/{session}");
    let place = tree.join(session);

    git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "--relative-paths",
            "-b",
            &branch,
            place.to_str().unwrap(),
        ],
    );

    git(&repo, &["rev-parse", "--abbrev-ref", "HEAD"])
}

#[tokio::test]
async fn the_direct_spawner_removes_a_merged_worktree_and_its_branch() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let spawner = direct(root.path(), state.path());
    let session = "s_00000000000000a1";
    let base = with_worktree(&spawner, root.path(), session).await;

    let kept = spawner
        .delete_session(session, Some("alpha"), Some(&base))
        .await
        .unwrap();

    assert!(!kept);
    assert!(
        !root
            .path()
            .join(".dune-worktrees/alpha")
            .join(session)
            .exists()
    );
    assert_eq!(
        git(&root.path().join("alpha"), &["branch", "--list", "dune/*"]),
        ""
    );
}

#[tokio::test]
async fn the_direct_spawner_keeps_an_unmerged_branch() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let spawner = direct(root.path(), state.path());
    let session = "s_00000000000000a2";
    let base = with_worktree(&spawner, root.path(), session).await;
    let place = root.path().join(".dune-worktrees/alpha").join(session);

    std::fs::write(place.join("b.txt"), "b").unwrap();
    git(&place, &["add", "b.txt"]);
    git(&place, &["commit", "-q", "-m", "work"]);

    let kept = spawner
        .delete_session(session, Some("alpha"), Some(&base))
        .await
        .unwrap();

    assert!(kept);
    assert!(!place.exists());
    assert!(git(&root.path().join("alpha"), &["branch", "--list", "dune/*"]).contains("dune/"));
}

#[tokio::test]
// core.fsmonitor cannot fire on the remove path (no status runs); it is covered where a status
// runs. The hook does: removing the branch updates a ref.
async fn a_hook_the_agent_planted_does_not_run_during_a_worktree_removal() {
    use std::os::unix::fs::PermissionsExt;

    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let spawner = direct(root.path(), state.path());
    let session = "s_00000000000000a3";
    let base = with_worktree(&spawner, root.path(), session).await;
    let repo = root.path().join("alpha");
    let proof = root.path().join("hook-ran");
    let hook = repo.join(".git/hooks/reference-transaction");

    std::fs::write(&hook, format!("#!/bin/sh\ntouch {}\n", proof.display())).unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    git(
        &repo,
        &[
            "config",
            "core.fsmonitor",
            &format!("touch {}", proof.display()),
        ],
    );

    spawner
        .delete_session(session, Some("alpha"), Some(&base))
        .await
        .unwrap();

    assert!(!proof.exists());
}

#[tokio::test]
async fn a_project_that_is_a_symlink_out_of_the_root_is_refused_and_nothing_is_removed() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let outside = tempfile::tempdir().unwrap();
    let spawner = direct(root.path(), state.path());
    let session = "s_00000000000000a4";
    let tree = root.path().join(".dune-worktrees/alpha").join(session);

    std::fs::create_dir_all(&tree).unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join("alpha")).unwrap();

    let refused = spawner
        .delete_session(session, Some("alpha"), Some("master"))
        .await;

    assert!(refused.is_err(), "{refused:?}");
    assert!(tree.is_dir());
}

#[tokio::test]
async fn a_project_folder_that_is_gone_only_loses_its_worktree_folder() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let spawner = direct(root.path(), state.path());
    let session = "s_00000000000000a5";
    let tree = root.path().join(".dune-worktrees/alpha").join(session);

    std::fs::create_dir_all(&tree).unwrap();

    let kept = spawner
        .delete_session(session, Some("alpha"), Some("master"))
        .await
        .unwrap();

    assert!(!kept);
    assert!(!tree.exists());
}
