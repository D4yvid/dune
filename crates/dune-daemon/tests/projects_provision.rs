//! Reserving, cloning and refusing project folders.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::PathBuf;
use std::time::Duration;

use dune_daemon::agents::SpawnError;
use dune_launcher::sandboxed::GIT_BASE_ARGS;
use dune_proto::{ErrorCode, Reply};
use support::projects_env::*;

#[tokio::test]
async fn a_failing_create_leaves_no_project_row() {
    let mut env = with(Failing {
        error: SpawnError::Internal("git init failed".to_owned()),
        root: None,
    })
    .await;

    assert_eq!(
        failure(&mut env.client, create("alpha")).await.0,
        ErrorCode::Internal
    );
    assert!(listed(&mut env.client).await.is_empty());
    // The name is free again.
    assert_eq!(
        failure(&mut env.client, create("alpha")).await.0,
        ErrorCode::Internal
    );
}

#[tokio::test]
async fn an_unregistered_folder_gets_the_import_hint() {
    let mut env = with_spawner().await;

    std::fs::create_dir(env.root.path().join("loose")).unwrap();

    let (code, message) = failure(&mut env.client, create("loose")).await;

    assert_eq!(code, ErrorCode::Conflict);
    assert!(message.contains("project.import"), "{message}");
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn spawner_messages_are_capped_and_hide_the_projects_root() {
    let message = format!("{} cannot make /srv/projects/a: denied", "é".repeat(2000));
    let mut env = with(Failing {
        error: SpawnError::Internal(message),
        root: Some(PathBuf::from("/srv/projects")),
    })
    .await;

    let (code, message) = failure(&mut env.client, create("alpha")).await;

    assert_eq!(code, ErrorCode::Internal);
    assert!(message.len() <= 512, "{}", message.len());
    assert!(
        message.ends_with("cannot make <projects>/a: denied"),
        "{message}"
    );
    assert!(!message.contains("/srv/projects"));
}

#[tokio::test]
async fn importing_by_url_clones_through_git_and_registers_the_project() {
    let root = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let git = fake_git(
        bin.path(),
        "mkdir \"$target\" && git init --quiet \"$target\"",
    );
    let state = tempfile::tempdir().unwrap();
    let spawner = direct(root.path(), state.path()).with_git(git, Duration::from_secs(30));
    let mut env = with(spawner).await;
    let Reply::Project { project } = env
        .client
        .request("c1", import_url("cloned", "https://example.com/cloned.git"))
        .await
    else {
        panic!("expected a project");
    };

    assert_eq!(project.name, "cloned");
    assert_eq!(listed(&mut env.client).await, vec![project]);
}

#[tokio::test]
async fn the_direct_clone_runs_git_with_the_guard_args_and_https_or_ssh_only() {
    let root = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let log = bin.path().join("git.log");
    let body = format!(
        "printf '%s\\n' \"$@\" > {log}; echo \"protocols=$GIT_ALLOW_PROTOCOL\" >> {log}; \
         echo \"nosystem=$GIT_CONFIG_NOSYSTEM global=$GIT_CONFIG_GLOBAL\" >> {log}; mkdir \"$target\"",
        log = log.display()
    );
    let git = fake_git(bin.path(), &body);
    let state = tempfile::tempdir().unwrap();
    let spawner = direct(root.path(), state.path()).with_git(git, Duration::from_secs(30));
    let mut env = with(spawner).await;
    let url = "https://example.com/cloned.git";

    env.client.request("c1", import_url("cloned", url)).await;

    let logged = std::fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = logged.lines().collect();
    let target = root.path().join("cloned").display().to_string();
    let mut expected: Vec<&str> = GIT_BASE_ARGS.to_vec();

    expected.extend(["clone", "--quiet", "--", url, &target]);
    expected.extend(["protocols=https:ssh", "nosystem=1 global=/dev/null"]);

    assert_eq!(lines, expected);
}

#[tokio::test]
async fn a_clone_url_the_policy_refuses_is_a_bad_request() {
    let mut env = with_spawner().await;

    for url in [
        "ext::sh -c id",
        "file:///etc",
        "https://-oProxyCommand=x",
        "git@-h:x",
    ] {
        let (code, _) = failure(&mut env.client, import_url("x", url)).await;

        assert_eq!(code, ErrorCode::BadRequest, "{url}");
    }

    assert!(listed(&mut env.client).await.is_empty());
    assert!(!env.root.path().join("x").exists());
}

#[tokio::test]
async fn a_timed_out_clone_removes_its_folder_and_row() {
    let root = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let git = fake_git(bin.path(), "mkdir \"$target\"; sleep 30");
    let state = tempfile::tempdir().unwrap();
    let spawner = direct(root.path(), state.path()).with_git(git, Duration::from_millis(300));
    let mut env = with(spawner).await;
    let (code, message) = failure(
        &mut env.client,
        import_url("slow", "https://example.com/s.git"),
    )
    .await;

    assert_eq!(code, ErrorCode::Internal);
    assert!(message.contains("timed out"), "{message}");
    assert!(!root.path().join("slow").exists());
    assert!(listed(&mut env.client).await.is_empty());
}

#[tokio::test]
async fn a_symlink_leaving_the_root_and_a_dotdot_path_are_refused() {
    let mut env = with_spawner().await;
    let outside = tempfile::tempdir().unwrap();
    let link = env.root.path().join("escape");

    std::os::unix::fs::symlink(outside.path(), &link).unwrap();

    assert_eq!(
        failure(&mut env.client, import_path("escape", &link))
            .await
            .0,
        ErrorCode::BadRequest
    );

    std::fs::create_dir(env.root.path().join("real")).unwrap();

    let dotdot = env.root.path().join("real/../real");

    assert_eq!(
        failure(&mut env.client, import_path("real", &dotdot))
            .await
            .0,
        ErrorCode::BadRequest
    );
    assert!(listed(&mut env.client).await.is_empty());
}
