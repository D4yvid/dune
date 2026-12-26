//! Deleting a session: its holder, session dir, scratch dir, worktree and merged branch go; an
//! unmerged branch stays.
#![allow(clippy::unwrap_used)]

mod support;

use dune_launcher::Context;
use dune_launcher::delete::delete_session;
use dune_launcher::protocol::Reply;
use dune_launcher::worktrees;
use support::repo::{S1, commit, demo, git, lines, log_git, new_worktree, repo, runner, worktree};

/// The session's own folders in the agent's home, as a holder spawn leaves them.
fn session_dirs(ctx: &Context, session: &str) -> [std::path::PathBuf; 2] {
    let dirs = [
        ctx.agent_home.join("scratch").join(session),
        ctx.agent_home
            .join(".local/state/dune/sessions")
            .join(session),
    ];

    for dir in &dirs {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("file"), "x").unwrap();
    }

    dirs
}

fn branches(ctx: &Context) -> String {
    git(
        &repo(ctx),
        &["branch", "--format=%(refname:short)", "--list", "dune/*"],
    )
}

#[tokio::test]
async fn delete_removes_the_scratch_the_worktree_and_a_merged_branch() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let dirs = session_dirs(&ctx, S1);

    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");

    // HEAD is elsewhere: `git branch -d` would call the branch unmerged.
    git(&repo(&ctx), &["switch", "--quiet", "-c", "elsewhere"]);

    let run = runner(&ctx);
    let outcome = worktrees::merge(&run, &run.paths(), S1, "main", None)
        .await
        .unwrap();

    assert!(outcome.commit.is_some());

    let reply = delete_session(&ctx, S1, Some("demo"), Some("main")).await;

    assert_eq!(reply, Reply::Deleted { kept_branch: false });
    assert!(dirs.iter().all(|dir| !dir.exists()));
    assert!(!worktree(&ctx, S1).exists());
    assert_eq!(branches(&ctx), "");
    assert_eq!(
        git(&repo(&ctx), &["worktree", "list", "--porcelain"])
            .lines()
            .filter(|line| line.starts_with("worktree "))
            .count(),
        1
    );
}

#[tokio::test]
async fn delete_keeps_an_unmerged_branch() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;

    new_worktree(&ctx, S1, "main").await;

    let tip = commit(&worktree(&ctx, S1), "a.txt", "a\n");

    std::fs::write(worktree(&ctx, S1).join("loose.txt"), "x").unwrap();

    let reply = delete_session(&ctx, S1, Some("demo"), Some("main")).await;

    assert_eq!(reply, Reply::Deleted { kept_branch: true });
    assert!(!worktree(&ctx, S1).exists());
    assert_eq!(branches(&ctx), format!("dune/{S1}"));
    assert_eq!(git(&repo(&ctx), &["rev-parse", &format!("dune/{S1}")]), tip);
}

#[tokio::test]
async fn deleting_a_project_root_session_runs_no_git() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = demo(&dir).await;
    let dirs = session_dirs(&ctx, S1);
    let log = log_git(&mut ctx, dir.path());

    let reply = delete_session(&ctx, S1, Some("demo"), None).await;

    assert_eq!(reply, Reply::Deleted { kept_branch: false });
    assert!(dirs.iter().all(|dir| !dir.exists()));
    assert_eq!(lines(&log), Vec::<String>::new());
}

#[tokio::test]
async fn a_missing_branch_is_not_reported_as_kept() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let tree = worktree(&ctx, S1);

    new_worktree(&ctx, S1, "main").await;
    commit(&tree, "a.txt", "a\n");
    git(
        &repo(&ctx),
        &["worktree", "remove", "--force", tree.to_str().unwrap()],
    );
    git(&repo(&ctx), &["branch", "-D", &format!("dune/{S1}")]);

    let reply = delete_session(&ctx, S1, Some("demo"), Some("main")).await;

    assert_eq!(reply, Reply::Deleted { kept_branch: false });
}

#[tokio::test]
async fn deleting_a_session_with_nothing_left_is_ok() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;

    for (project, base) in [
        (None, None),
        (Some("demo"), None),
        (Some("demo"), Some("main")),
    ] {
        assert_eq!(
            delete_session(&ctx, S1, project, base).await,
            Reply::Deleted { kept_branch: false }
        );
    }

    // A bad id is refused before anything runs.
    assert!(matches!(
        delete_session(&ctx, "../x", None, None).await,
        Reply::Error { .. }
    ));
}

#[tokio::test]
async fn the_delete_request_answers_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = std::sync::Arc::new(demo(&dir).await);
    let request = dune_launcher::protocol::Request::DeleteSession {
        session: S1.to_owned(),
        project: None,
        worktree_base: Some("main".to_owned()),
    };

    // A worktree base without its project is refused.
    assert!(matches!(
        dune_launcher::server::dispatch(request, std::sync::Arc::clone(&ctx)).await,
        Reply::Error { .. }
    ));

    let request = dune_launcher::protocol::Request::DeleteSession {
        session: S1.to_owned(),
        project: Some("demo".to_owned()),
        worktree_base: None,
    };

    assert_eq!(
        dune_launcher::server::dispatch(request, ctx).await,
        Reply::Deleted { kept_branch: false }
    );
}
