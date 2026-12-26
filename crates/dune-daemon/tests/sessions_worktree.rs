//! Worktree sessions: each works in its own worktree on `dune/<session>`, from the base given or
//! the project's current branch.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::Path;

use dune_proto::model::session::WorkMode;
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Command, ErrorCode};
use support::sessions_env::*;
use support::worktree_env::*;

#[tokio::test]
async fn a_worktree_session_runs_in_its_own_worktree_on_its_branch() {
    let mut env = env().await;
    let session = after_a_pwd(&mut env.client).await;

    let dirs = reported_dirs(&mut env.client, &session.id).await;
    let suffix = format!(".dune-worktrees/alpha/{}", session.id);

    assert_eq!(dirs.len(), 1, "{dirs:?}");
    assert!(dirs[0].ends_with(&suffix), "{dirs:?}");
    assert_eq!(
        git(Path::new(&dirs[0]), &["branch", "--show-current"]),
        format!("dune/{}", session.id)
    );
}

#[tokio::test]
async fn the_base_defaults_to_the_projects_current_branch() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;

    git(
        &env.root.path().join("alpha"),
        &["checkout", "-q", "-b", "dev"],
    );

    let session = started(&mut env.client, worktree_start(Some(&alpha), None, None)).await;

    assert_eq!(session.base.as_deref(), Some("dev"));
}

#[tokio::test]
async fn a_detached_project_head_needs_a_base() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;

    git(
        &env.root.path().join("alpha"),
        &["checkout", "-q", "--detach"],
    );

    assert_eq!(
        refused(&mut env.client, worktree_start(Some(&alpha), None, None)).await,
        (
            ErrorCode::BadRequest,
            "the project has no current branch; pass base".to_owned()
        )
    );
}

#[tokio::test]
async fn a_worktree_session_needs_a_project() {
    let mut env = env().await;

    assert_eq!(
        refused(&mut env.client, worktree_start(None, Some("main"), None)).await,
        (
            ErrorCode::BadRequest,
            "a worktree session needs a project".to_owned()
        )
    );
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn a_bad_base_is_a_bad_request() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;
    let (code, message) = refused(
        &mut env.client,
        worktree_start(Some(&alpha), Some("nope"), None),
    )
    .await;

    assert_eq!(code, ErrorCode::BadRequest);
    assert!(message.contains("nope"), "{message}");
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn close_keeps_the_worktree_and_a_reopened_session_works_in_it() {
    let mut env = env().await;
    let session = after_a_pwd(&mut env.client).await;
    close(&mut env.client, &session.id).await;

    let tree = worktree(&env, "alpha", &session.id);

    assert!(tree.is_dir());

    // The reopened agent gets the harness instructions with its first prompt again.
    prompt(&mut env.client, &session.id, "hi").await;
    turn_end(&mut env.client).await;
    pwd_turn(&mut env.client, &session.id).await;

    let dirs = reported_dirs(&mut env.client, &session.id).await;

    assert_eq!(dirs.len(), 2, "{dirs:?}");
    assert_eq!(dirs[0], dirs[1]);
    assert!(dirs[1].ends_with(&format!(".dune-worktrees/alpha/{}", session.id)));
}

#[tokio::test]
async fn listed_sessions_carry_mode_workdir_branch_and_base() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;
    let session = started(
        &mut env.client,
        worktree_start(Some(&alpha), Some("main"), None),
    )
    .await;
    let listed = listed(&mut env.client).await;
    let shown = listed.iter().find(|s| s.id == session.id).unwrap();
    let suffix = format!(".dune-worktrees/alpha/{}", session.id);

    assert_eq!(shown.mode, WorkMode::Worktree);
    assert!(
        shown.workdir.as_deref().unwrap().ends_with(&suffix),
        "{shown:?}"
    );
    assert_eq!(shown.branch, Some(format!("dune/{}", session.id)));
    assert_eq!(shown.base.as_deref(), Some("main"));
}

#[tokio::test]
async fn a_project_root_session_records_its_workdir_at_its_first_connect() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;
    let session = started(&mut env.client, start_command(Some("hi"), Some(&alpha))).await;

    turn_end(&mut env.client).await;

    let listed = listed(&mut env.client).await;
    let shown = listed.iter().find(|s| s.id == session.id).unwrap();

    assert_eq!(shown.mode, WorkMode::ProjectRoot);
    assert!(
        shown.workdir.as_deref().unwrap().ends_with("alpha"),
        "{shown:?}"
    );
}

#[tokio::test]
async fn a_created_project_has_a_first_commit_on_main() {
    let mut env = env().await;

    project(&mut env.client, "alpha").await;

    let folder = env.root.path().join("alpha");

    assert_eq!(git(&folder, &["branch", "--show-current"]), "main");
    assert_eq!(git(&folder, &["rev-list", "--count", "main"]), "1");
}

/// `session.start` of a project-root session of `project` with `mode` and `base`.
fn start_with(project: &str, mode: Option<WorkMode>, base: Option<&str>) -> Command {
    let mut command = start_command(None, Some(project));

    if let Command::SessionStart {
        mode: wanted,
        base: from,
        ..
    } = &mut command
    {
        *wanted = mode;
        *from = base.map(str::to_owned);
    }

    command
}

#[tokio::test]
async fn a_base_on_a_project_root_start_is_a_bad_request() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;
    let command = start_with(&alpha, Some(WorkMode::ProjectRoot), Some("main"));

    assert_eq!(
        refused(&mut env.client, command).await,
        (
            ErrorCode::BadRequest,
            "only a worktree session has a base".to_owned()
        )
    );
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn an_unknown_mode_is_a_bad_request() {
    let mut env = env().await;
    let alpha = project(&mut env.client, "alpha").await;
    let command = start_with(&alpha, Some(WorkMode::Unknown), None);

    assert_eq!(
        refused(&mut env.client, command).await,
        (ErrorCode::BadRequest, "unknown session mode".to_owned())
    );
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn a_worktree_start_shows_its_checkout_warnings() {
    let mut env = env().await;
    let session = lfs_worktree_session(&mut env, None).await;
    let notice = session.notice.unwrap_or_default();

    assert!(notice.contains("LFS"), "{notice:?}");
}

#[tokio::test]
async fn checkout_warnings_stay_in_the_transcript_after_a_prompt_and_a_restart() {
    let mut env = env().await;
    let session = lfs_worktree_session(&mut env, Some("hi")).await;

    turn_end(&mut env.client).await;

    // A fresh client of a restarted daemon still finds the warning.
    let mut env = env.restart().await;
    let notices: Vec<String> = transcript(&mut env.client, &session.id)
        .await
        .into_iter()
        .filter_map(|item| match item {
            SessionItem::Notice { text } => Some(text),
            _ => None,
        })
        .collect();

    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(notices[0].contains("LFS"), "{notices:?}");
}
