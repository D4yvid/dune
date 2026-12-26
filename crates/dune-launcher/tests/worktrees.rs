//! Worktree creation through the launcher's sandboxed git, with stand-ins for `setpriv` and
//! `bwrap` and a real git.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::PathBuf;
use std::sync::Arc;

use dune_launcher::protocol::{EngineKind, ErrorCode, Reply, Request, SpawnHolder};
use dune_launcher::sandboxed::FailureKind;
use dune_launcher::server::dispatch;
use dune_launcher::worktrees;
use support::repo::{
    S1, commit, demo, git, lines, log_setpriv, new_worktree, repo, runner, worktree,
};

#[tokio::test]
async fn a_worktree_is_made_on_its_own_branch_from_the_base() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let run = runner(&ctx);
    let branch = worktrees::create(&run, &run.paths(), S1, "main")
        .await
        .unwrap()
        .branch;

    let tree = worktree(&ctx, S1);

    assert_eq!(branch, format!("dune/{S1}"));
    assert_eq!(
        git(&tree, &["symbolic-ref", "HEAD"]),
        format!("refs/heads/{branch}")
    );
    assert_eq!(
        git(&tree, &["rev-parse", "HEAD"]),
        git(&repo(&ctx), &["rev-parse", "main"])
    );
    assert_eq!(
        git(&repo(&ctx), &["symbolic-ref", "HEAD"]),
        "refs/heads/main"
    );
}

#[tokio::test]
async fn the_first_worktree_of_a_project_creates_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = demo(&dir).await;
    let folder = ctx.projects_root.join(".dune-worktrees");

    assert!(!folder.exists());

    let log = log_setpriv(&mut ctx, dir.path());

    new_worktree(&ctx, S1, "main").await;

    let lines = lines(&log);
    let mkdir = lines
        .iter()
        .position(|line| line.contains("mkdir -p --") && line.contains(".dune-worktrees/demo"))
        .unwrap();
    let bwrap = ctx.bwrap.to_string_lossy().into_owned();
    let first_sandbox = lines.iter().position(|line| line.contains(&bwrap)).unwrap();

    assert!(mkdir < first_sandbox, "{lines:#?}");
    assert!(folder.join("demo").is_dir());
    assert!(!lines[mkdir].contains(&bwrap), "the mkdir ran inside bwrap");
}

#[tokio::test]
async fn a_missing_base_is_a_bad_request() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;
    let run = runner(&ctx);
    let failure = worktrees::create(&run, &run.paths(), S1, "nope")
        .await
        .unwrap_err();

    assert_eq!(failure.kind, FailureKind::BadRequest);
    assert_eq!(failure.message, "unknown base nope");
    assert!(!worktree(&ctx, S1).exists());
}

#[tokio::test]
async fn the_worktree_git_file_is_relative() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = demo(&dir).await;

    new_worktree(&ctx, S1, "main").await;

    let gitfile = std::fs::read_to_string(worktree(&ctx, S1).join(".git")).unwrap();
    let back =
        std::fs::read_to_string(repo(&ctx).join(".git/worktrees").join(S1).join("gitdir")).unwrap();

    assert_eq!(
        gitfile,
        format!("gitdir: ../../../demo/.git/worktrees/{S1}\n")
    );
    assert_eq!(
        back,
        format!("../../../../.dune-worktrees/demo/{S1}/.git\n")
    );
}

#[tokio::test]
async fn the_create_request_answers_the_sandbox_workdir() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Arc::new(demo(&dir).await);
    let request = |base: &str| Request::CreateWorktree {
        project: "demo".to_owned(),
        session: S1.to_owned(),
        base: base.to_owned(),
    };

    assert_eq!(
        dispatch(request("main"), Arc::clone(&ctx)).await,
        Reply::Worktree {
            workdir: PathBuf::from("/work/.dune-worktrees/demo").join(S1),
            branch: format!("dune/{S1}"),
            warnings: Vec::new(),
        }
    );

    for bad in ["-x", "nope"] {
        let reply = dispatch(request(bad), Arc::clone(&ctx)).await;

        assert!(
            matches!(
                reply,
                Reply::Error {
                    error: ErrorCode::BadRequest,
                    ..
                }
            ),
            "{reply:?}"
        );
    }
}

#[tokio::test]
async fn a_refused_merge_is_a_conflict_with_its_reason() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Arc::new(demo(&dir).await);

    new_worktree(&ctx, S1, "main").await;
    commit(&worktree(&ctx, S1), "a.txt", "a\n");
    commit(&repo(&ctx), "b.txt", "b\n");
    std::fs::write(repo(&ctx).join("b.txt"), "edited\n").unwrap();

    let request = Request::MergeWorktree {
        project: "demo".to_owned(),
        session: S1.to_owned(),
        base: "main".to_owned(),
        into: None,
    };

    assert_eq!(
        dispatch(request, Arc::clone(&ctx)).await,
        Reply::error(
            ErrorCode::Conflict,
            "the project folder has uncommitted changes on main"
        )
    );
}

#[tokio::test]
async fn a_worktree_holder_needs_its_project_and_its_worktree() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Arc::new(demo(&dir).await);
    let spawn = |project: Option<&str>| {
        Request::SpawnHolder(SpawnHolder {
            session: S1.to_owned(),
            // A real program, so that only the work dir can be refused.
            engine_argv: vec![ctx.sh.to_string_lossy().into_owned()],
            engine_kind: EngineKind::Acp,
            project: project.map(str::to_owned),
            account: None,
            env: Default::default(),
            worktree: true,
        })
    };

    for (project, expected) in [(None, "needs a project"), (Some("demo"), "does not exist")] {
        let reply = dispatch(spawn(project), Arc::clone(&ctx)).await;

        let Reply::Error { error, message } = reply else {
            panic!("{reply:?}");
        };

        assert_eq!(error, ErrorCode::BadRequest);
        assert!(message.contains(expected), "{message}");
    }
}
