//! `session.merge` brings a worktree session's committed work back into its base; a delete
//! takes the worktree with it, even during a start.
#![allow(clippy::unwrap_used)]

mod support;

use dune_proto::model::session::{MergeResult, SessionState};
use dune_proto::{ErrorCode, Event, Reply};
use support::delete_doubles::{delete, delete_command, held_start_env, marked};
use support::sessions_env::*;
use support::worktree_env::*;

#[tokio::test]
async fn merge_brings_the_sessions_commits_into_the_base() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;
    let session = started(&mut env.client, worktree_start(Some(&alpha), None, None)).await;
    let tree = worktree(&env, "alpha", &session.id);

    std::fs::write(tree.join("work.txt"), "work\n").unwrap();
    git(&tree, &["add", "work.txt"]);
    git(&tree, &["commit", "-q", "-m", "the session's work"]);

    let result = match ask(&mut env.client, "merge", merge_command(&session.id)).await {
        Reply::SessionMerged { result } => result,
        other => panic!("expected a merge, got {other:?}"),
    };

    assert!(result.commit.is_some(), "{result:?}");
    assert!(result.conflicts.is_empty());
    assert_eq!(result.uncommitted, 0);
    assert!(
        git(
            &env.root.path().join("alpha"),
            &["log", "main", "--format=%s"]
        )
        .contains("the session's work")
    );

    // Nothing left to merge: no commit the second time.
    let again = ask(&mut env.client, "merge", merge_command(&session.id)).await;

    assert_eq!(
        again,
        Reply::SessionMerged {
            result: MergeResult {
                commit: None,
                conflicts: Vec::new(),
                uncommitted: 0,
                warnings: Vec::new(),
            }
        }
    );
}

#[tokio::test]
async fn a_merge_into_a_dirty_base_is_a_conflict() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;
    let folder = env.root.path().join("alpha");

    std::fs::write(folder.join("work.txt"), "base\n").unwrap();
    git(&folder, &["add", "work.txt"]);
    git(&folder, &["commit", "-q", "-m", "base"]);

    let session = started(&mut env.client, worktree_start(Some(&alpha), None, None)).await;
    let tree = worktree(&env, "alpha", &session.id);

    std::fs::write(tree.join("work.txt"), "session\n").unwrap();
    git(&tree, &["commit", "-qam", "session"]);
    std::fs::write(folder.join("work.txt"), "owner edits\n").unwrap();

    let before = git(&folder, &["rev-parse", "main"]);
    let (code, message) = refused(&mut env.client, merge_command(&session.id)).await;

    assert_eq!(code, ErrorCode::Conflict, "{message}");
    assert_eq!(
        message,
        "the project folder has uncommitted changes on main"
    );
    assert_eq!(git(&folder, &["rev-parse", "main"]), before);
    assert_eq!(
        std::fs::read_to_string(folder.join("work.txt")).unwrap(),
        "owner edits\n"
    );
}

#[tokio::test]
async fn merging_a_project_root_session_is_a_bad_request() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;
    let session = started(&mut env.client, start_command(None, Some(&alpha))).await;

    assert_eq!(
        refused(&mut env.client, merge_command(&session.id)).await,
        (
            ErrorCode::BadRequest,
            "only worktree sessions merge".to_owned()
        )
    );
}

#[tokio::test]
async fn delete_removes_an_unchanged_worktree_and_its_branch() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;
    let session = started(&mut env.client, worktree_start(Some(&alpha), None, None)).await;
    let tree = worktree(&env, "alpha", &session.id);

    assert!(tree.is_dir());

    delete(&mut env.client, &session.id).await;

    assert!(!tree.exists());
    assert_eq!(
        git(
            &env.root.path().join("alpha"),
            &["branch", "--list", "dune/*"]
        ),
        ""
    );
}

#[tokio::test]
async fn a_worktree_start_cancelled_by_a_delete_leaves_no_worktree() {
    let (mut env, gate) = held_start_env(Default::default()).await;
    let alpha = project(&mut env.client, "alpha").await;

    env.client
        .send_command("start", worktree_start(Some(&alpha), None, Some("hi")))
        .await;

    let starting = state(&mut env.client, SessionState::Starting).await;

    gate.spawn_entered.notified().await;

    let tree = worktree(&env, "alpha", &starting.id);

    assert!(tree.is_dir());

    env.client
        .send_command("del", delete_command(&starting.id))
        .await;
    marked(&mut env.client, &starting.id).await;
    gate.spawn_release.notify_one();
    events_until(
        &mut env.client,
        |event| matches!(event, Event::Result(r) if r.id == "del"),
    )
    .await;

    assert!(!tree.exists());
    assert_eq!(
        git(
            &env.root.path().join("alpha"),
            &["branch", "--list", "dune/*"]
        ),
        ""
    );
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn a_merge_says_that_lfs_files_stay_pointers() {
    let mut env = env().await;
    let session = lfs_worktree_session(&mut env, None).await;
    let tree = worktree(&env, "alpha", &session.id);

    std::fs::write(tree.join("work.txt"), "work\n").unwrap();
    git(&tree, &["add", "work.txt"]);
    git(&tree, &["commit", "-q", "-m", "work"]);

    let result = match ask(&mut env.client, "merge", merge_command(&session.id)).await {
        Reply::SessionMerged { result } => result,
        other => panic!("expected a merge, got {other:?}"),
    };

    assert!(result.commit.is_some());
    assert!(
        result.warnings.iter().any(|w| w.contains("LFS")),
        "{result:?}"
    );
}
