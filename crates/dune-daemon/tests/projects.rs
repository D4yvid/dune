//! Real projects: created, imported and listed through the spawner and the store.
#![allow(clippy::unwrap_used)]

mod support;

use std::path::Path;
use std::sync::Arc;

use dune_daemon::agents::DirectSpawner;
use dune_proto::{Command, ErrorCode, Event, Reply};
use support::{Setup, TestServer, WsClient, start_with};

struct Env {
    server: TestServer,
    client: WsClient,
    root: tempfile::TempDir,
    _state: tempfile::TempDir,
}

async fn with_spawner() -> Env {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let spawner = DirectSpawner::new(
        root.path().to_owned(),
        state.path().to_owned(),
        env!("CARGO_BIN_EXE_dune").into(),
    );

    connect(
        Setup {
            spawner: Some(Arc::new(spawner)),
            ..Setup::default()
        },
        root,
        state,
    )
    .await
}

async fn connect(setup: Setup, root: tempfile::TempDir, state: tempfile::TempDir) -> Env {
    let server = start_with(setup).await;
    let token = server.login("laptop").await;
    let mut client = server.ws(&token).await;

    client.hello(None).await;

    Env {
        server,
        client,
        root,
        _state: state,
    }
}

/// The `(code, message)` an error event carries.
async fn failure(client: &mut WsClient, command: Command) -> (ErrorCode, String) {
    client.send_command("c1", command).await;

    match client.next_envelope().await.event {
        Event::Error(error) => (error.code, error.message),
        other => panic!("expected an error, got {other:?}"),
    }
}

fn create(name: &str) -> Command {
    Command::ProjectCreate {
        name: name.to_owned(),
    }
}

fn import_path(name: &str, path: &Path) -> Command {
    Command::ProjectImport {
        name: name.to_owned(),
        path: Some(path.display().to_string()),
        url: None,
    }
}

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
    };

    assert_eq!(
        failure(&mut env.client, neither).await.0,
        ErrorCode::BadRequest
    );

    let both = Command::ProjectImport {
        name: "x".to_owned(),
        path: Some("/work/x".to_owned()),
        url: Some("https://example.com/x.git".to_owned()),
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
