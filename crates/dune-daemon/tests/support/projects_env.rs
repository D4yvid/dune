//! Helpers for the project command tests: a server with a spawner and a client.
#![allow(dead_code, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use dune_daemon::agents::{
    DirectSpawner, HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner,
};
use dune_proto::{Command, ErrorCode, Event, Reply};

use super::{Setup, TestServer, WsClient, start_with};

pub struct Env {
    pub server: TestServer,
    pub client: WsClient,
    pub root: tempfile::TempDir,
    _state: tempfile::TempDir,
}

pub fn direct(root: &Path, state: &Path) -> DirectSpawner {
    DirectSpawner::new(
        root.to_owned(),
        state.to_owned(),
        env!("CARGO_BIN_EXE_dune").into(),
    )
}

pub async fn with_spawner() -> Env {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let spawner = direct(root.path(), state.path());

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

/// A server whose spawner is `spawner` (the dirs only keep the temp dirs alive).
pub async fn with(spawner: impl Spawner + 'static) -> Env {
    let setup = Setup {
        spawner: Some(Arc::new(spawner)),
        ..Setup::default()
    };

    connect(
        setup,
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    )
    .await
}

pub async fn listed(client: &mut WsClient) -> Vec<dune_proto::model::project::Project> {
    match client.request("list", Command::ProjectList).await {
        Reply::ProjectList { projects } => projects,
        other => panic!("expected a project list, got {other:?}"),
    }
}

/// A spawner whose project calls fail with `error`.
#[derive(Debug)]
pub struct Failing {
    pub error: SpawnError,
    pub root: Option<PathBuf>,
}

impl Spawner for Failing {
    fn spawn_holder(&self, _: HolderRequest) -> SpawnFuture<'_, HolderHandle> {
        Box::pin(async { Err(self.error.clone()) })
    }

    fn create_project<'a>(&'a self, _: &'a str) -> SpawnFuture<'a, PathBuf> {
        Box::pin(async { Err(self.error.clone()) })
    }

    fn clone_project<'a>(&'a self, _: &'a str, _: &'a str) -> SpawnFuture<'a, PathBuf> {
        Box::pin(async { Err(self.error.clone()) })
    }

    fn import_project<'a>(&'a self, _: &'a Path) -> SpawnFuture<'a, PathBuf> {
        Box::pin(async { Err(self.error.clone()) })
    }

    fn kill_holder<'a>(&'a self, _: &'a str) -> SpawnFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn projects_root(&self) -> Option<&Path> {
        self.root.as_deref()
    }
}

pub fn import_url(name: &str, url: &str) -> Command {
    Command::ProjectImport {
        name: name.to_owned(),
        path: None,
        url: Some(url.to_owned()),
        init_profile_id: None,
    }
}

/// An executable `git` stand-in that runs `body`; `$target` is the clone target (its last
/// argument).
pub fn fake_git(dir: &Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let path = dir.join("git");
    let script = format!("#!/bin/sh\nfor target; do :; done\n{body}\n");

    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();

    path
}

pub async fn connect(setup: Setup, root: tempfile::TempDir, state: tempfile::TempDir) -> Env {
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
pub async fn failure(client: &mut WsClient, command: Command) -> (ErrorCode, String) {
    client.send_command("c1", command).await;

    match client.next_envelope().await.event {
        Event::Error(error) => (error.code, error.message),
        other => panic!("expected an error, got {other:?}"),
    }
}

pub fn create(name: &str) -> Command {
    Command::ProjectCreate {
        name: name.to_owned(),
        init_profile_id: None,
    }
}

pub fn import_path(name: &str, path: &Path) -> Command {
    Command::ProjectImport {
        name: name.to_owned(),
        path: Some(path.display().to_string()),
        url: None,
        init_profile_id: None,
    }
}
