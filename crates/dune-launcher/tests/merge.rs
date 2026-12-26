//! Merging a session's worktree branch back into its base, with stand-ins for `setpriv` and
//! `bwrap` and a real git.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::Path;

use dune_launcher::Context;
use dune_launcher::protocol::MergeOutcome;
use dune_launcher::worktrees::{self, MergeRefusal};
use support::repo::{S1, S2, commit, demo, git, new_worktree, repo, runner, worktree};
use support::script;

async fn merge(
    ctx: &Context,
    base: &str,
    into: Option<&str>,
) -> Result<MergeOutcome, MergeRefusal> {
    let run = runner(ctx);

    worktrees::merge(&run, &run.paths(), S1, base, into).await
}

/// What a refused merge must leave as it was: the branch tips, the status and the files.
fn snapshot(dir: &Path, base: &str) -> (String, String, String, String) {
    (
        git(dir, &["rev-parse", base]),
        git(dir, &["rev-parse", &format!("dune/{S1}")]),
        git(dir, &["status", "--porcelain"]),
        std::fs::read_to_string(dir.join("README")).unwrap_or_default(),
    )
}

#[tokio::test]
async fn a_clean_branch_merges_into_a_base_nobody_has_checked_out() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let old = git(&repo(&ctx), &["rev-parse", "main"]);

    git(&repo(&ctx), &["branch", "trunk"]);
    new_worktree(&ctx, S1, "trunk").await;

    let tip = commit(&worktree(&ctx, S1), "a.txt", "a\n");
    let outcome = merge(&ctx, "trunk", None).await.unwrap();
    let merged = outcome.commit.clone().unwrap();

    assert_eq!(git(&repo(&ctx), &["rev-parse", "trunk"]), merged);
    assert_eq!(
        git(&repo(&ctx), &["log", "-1", "--format=%P%n%s", &merged]),
        format!("{old} {tip}\nMerge branch 'dune/{S1}' into trunk")
    );
    assert_eq!(outcome.conflicts, Vec::<String>::new());
    assert!(!outcome.packages_changed);
    assert_eq!(git(&repo(&ctx), &["rev-parse", "main"]), old);
    assert!(!repo(&ctx).join("a.txt").exists());
}

#[tokio::test]
async fn a_merge_into_the_checked_out_base_updates_a_clean_project_folder() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;

    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");

    let merged = merge(&ctx, "main", None).await.unwrap().commit.unwrap();

    assert_eq!(git(&repo(&ctx), &["rev-parse", "HEAD"]), merged);
    assert_eq!(
        std::fs::read_to_string(repo(&ctx).join("a.txt")).unwrap(),
        "a\n"
    );
    assert_eq!(git(&repo(&ctx), &["status", "--porcelain"]), "");
}

#[tokio::test]
async fn a_merge_into_a_dirty_checked_out_base_is_refused_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;

    commit(&repo(&ctx), "README", "one\n");
    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");
    std::fs::write(repo(&ctx).join("README"), "edited\n").unwrap();

    let before = snapshot(&repo(&ctx), "main");

    assert_eq!(
        merge(&ctx, "main", None).await,
        Err(MergeRefusal::Dirty(
            "the project folder has uncommitted changes on main".to_owned()
        ))
    );
    assert_eq!(snapshot(&repo(&ctx), "main"), before);
    assert!(!repo(&ctx).join("a.txt").exists());
}

#[tokio::test]
async fn a_base_checked_out_in_another_worktree_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;

    git(&repo(&ctx), &["branch", "trunk"]);
    new_worktree(&ctx, S2, "main").await;
    git(&worktree(&ctx, S2), &["switch", "--quiet", "trunk"]);
    new_worktree(&ctx, S1, "trunk").await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");

    let before = snapshot(&repo(&ctx), "trunk");

    assert_eq!(
        merge(&ctx, "trunk", None).await,
        Err(MergeRefusal::CheckedOut(
            "trunk is checked out in another worktree".to_owned()
        ))
    );
    assert_eq!(snapshot(&repo(&ctx), "trunk"), before);
    assert!(!worktree(&ctx, S2).join("a.txt").exists());
}

#[tokio::test]
async fn conflicting_changes_are_listed_and_nothing_changes() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;

    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "README", "theirs\n");
    commit(&repo(&ctx), "README", "ours\n");

    let before = snapshot(&repo(&ctx), "main");
    let outcome = merge(&ctx, "main", None).await.unwrap();

    assert_eq!(outcome.commit, None);
    assert_eq!(outcome.conflicts, vec!["README".to_owned()]);
    assert_eq!(snapshot(&repo(&ctx), "main"), before);
}

#[tokio::test]
async fn an_already_merged_branch_reports_no_commit() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let before = git(&repo(&ctx), &["rev-parse", "main"]);

    new_worktree(&ctx, S1, "main").await;

    let outcome = merge(&ctx, "main", None).await.unwrap();

    assert_eq!(outcome.commit, None);
    assert!(outcome.conflicts.is_empty());
    assert_eq!(git(&repo(&ctx), &["rev-parse", "main"]), before);
}

#[tokio::test]
async fn uncommitted_worktree_files_are_counted() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let tree = worktree(&ctx, S1);

    new_worktree(&ctx, S1, "main").await;
    commit(&tree, "a.txt", "a\n");
    std::fs::write(tree.join("a.txt"), "changed\n").unwrap();
    std::fs::write(tree.join("new.txt"), "new\n").unwrap();

    let outcome = merge(&ctx, "main", None).await.unwrap();

    assert!(outcome.commit.is_some());
    assert_eq!(outcome.uncommitted, 2);
}

#[tokio::test]
async fn a_merge_reports_a_changed_package_set() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;

    new_worktree(&ctx, S1, "main").await;
    commit(
        &worktree(&ctx, S1),
        ".dune/packages.nix",
        "{ pkgs }: [ pkgs.jq ]\n",
    );

    assert!(merge(&ctx, "main", None).await.unwrap().packages_changed);
}

#[tokio::test]
async fn a_merge_into_the_worktree_named_by_into_fast_forwards_it() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let base = format!("dune/{S2}");

    new_worktree(&ctx, S2, "main").await;
    new_worktree(&ctx, S1, &base).await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");

    let merged = merge(&ctx, &base, Some(S2)).await.unwrap().commit.unwrap();

    assert_eq!(git(&worktree(&ctx, S2), &["rev-parse", "HEAD"]), merged);
    assert_eq!(
        std::fs::read_to_string(worktree(&ctx, S2).join("a.txt")).unwrap(),
        "a\n"
    );

    // A dirty `into` worktree is refused like a dirty project folder.
    commit(&worktree(&ctx, S1), "b.txt", "b\n");
    std::fs::write(worktree(&ctx, S2).join("a.txt"), "edited\n").unwrap();

    assert_eq!(
        merge(&ctx, &base, Some(S2)).await,
        Err(MergeRefusal::Dirty(format!(
            "the worktree of {S2} has uncommitted changes"
        )))
    );
    assert_eq!(git(&worktree(&ctx, S2), &["rev-parse", "HEAD"]), merged);
}

#[tokio::test]
async fn git_runs_with_hooks_off() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let hooks = dir.path().join("evil-hooks");
    let marker = dir.path().join("post-merge.ran");
    let body = format!("#!/bin/sh\ntouch '{}'\n", marker.display());

    std::fs::create_dir(&hooks).unwrap();
    script(&hooks.join("post-merge"), &body);
    script(&repo(&ctx).join(".git/hooks/post-merge"), &body);

    let hooks_path = hooks.to_str().unwrap();
    let configured = script(&dir.path().join("configured"), &body);

    git(&repo(&ctx), &["config", "core.hooksPath", hooks_path]);
    git(&repo(&ctx), &["config", "hook.evil.event", "post-merge"]);
    git(
        &repo(&ctx),
        &["config", "hook.evil.command", configured.to_str().unwrap()],
    );
    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");

    let merged = merge(&ctx, "main", None).await.unwrap().commit.unwrap();

    assert_eq!(git(&repo(&ctx), &["rev-parse", "HEAD"]), merged);
    assert!(!marker.exists(), "a post-merge hook ran");
}
