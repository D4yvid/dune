//! Real projects: created, imported and listed through the spawner and the store.
#![allow(clippy::unwrap_used)]

mod support;

use dune_proto::{Command, ErrorCode, Reply};
use support::Setup;
use support::projects_env::*;

#[tokio::test]
async fn creating_a_project_makes_a_git_repo_and_lists_it() {
    let mut env = with_spawner().await;
    let Reply::Project { project } = env.client.request("c1", create("alpha")).await else {
        panic!("expected a project");
    };

    assert_eq!(project.name, "alpha");
    assert!(env.root.path().join("alpha/.git").is_dir());

    let Reply::ProjectList { projects } = env.client.request("c2", Command::ProjectList).await
    else {
        panic!("expected a project list");
    };

    assert_eq!(projects, vec![project]);
}

#[tokio::test]
async fn importing_a_path_outside_the_root_is_a_bad_request() {
    let mut env = with_spawner().await;
    let outside = tempfile::tempdir().unwrap();
    let (code, _) = failure(&mut env.client, import_path("out", outside.path())).await;

    assert_eq!(code, ErrorCode::BadRequest);

    let neither = Command::ProjectImport {
        name: "x".to_owned(),
        path: None,
        url: None,
        init_profile_id: None,
    };

    assert_eq!(
        failure(&mut env.client, neither).await.0,
        ErrorCode::BadRequest
    );

    let both = Command::ProjectImport {
        name: "x".to_owned(),
        path: Some("/work/x".to_owned()),
        url: Some("https://example.com/x.git".to_owned()),
        init_profile_id: None,
    };

    assert_eq!(
        failure(&mut env.client, both).await.0,
        ErrorCode::BadRequest
    );

    let Reply::ProjectList { projects } = env.client.request("c2", Command::ProjectList).await
    else {
        panic!("expected a project list");
    };

    assert!(projects.is_empty());
}

#[tokio::test]
async fn importing_a_folder_inside_the_root_registers_it() {
    let mut env = with_spawner().await;

    std::fs::create_dir(env.root.path().join("beta")).unwrap();

    let path = env.root.path().join("beta");
    let Reply::Project { project } = env.client.request("c1", import_path("beta", &path)).await
    else {
        panic!("expected a project");
    };

    assert_eq!(project.name, "beta");
    assert_eq!(
        failure(&mut env.client, import_path("beta2", &path))
            .await
            .0,
        ErrorCode::Conflict
    );
}

#[tokio::test]
async fn a_duplicate_project_name_is_a_conflict() {
    let mut env = with_spawner().await;

    env.client.request("c1", create("alpha")).await;

    assert_eq!(
        failure(&mut env.client, create("alpha")).await.0,
        ErrorCode::Conflict
    );
    assert_eq!(
        failure(&mut env.client, create("../x")).await.0,
        ErrorCode::BadRequest
    );
}

#[tokio::test]
async fn without_a_spawner_session_commands_are_not_available() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let mut env = connect(Setup::default(), root, state).await;
    let start = Command::SessionStart {
        profile_id: "p".to_owned(),
        project_id: None,
        title: None,
        prompt: None,
        mode: None,
        base: None,
    };
    let (code, message) = failure(&mut env.client, start).await;

    assert_eq!(code, ErrorCode::NotAvailable);
    assert_eq!(
        message,
        "agents need the launcher (see docs/install/docker.md)"
    );
    assert_eq!(
        failure(&mut env.client, create("alpha")).await.0,
        ErrorCode::NotAvailable
    );
    drop(env.server);
}
