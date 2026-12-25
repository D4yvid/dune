//! Stopping holders through the spawners: a kill, and the close of a session, which also
//! removes its folders.
#![allow(clippy::unwrap_used)]

mod support;

use std::os::unix::net::UnixStream;

use dune_daemon::agents::{LauncherSpawner, Spawner};
use support::projects_env::direct;
use support::spawner_env::{fake_launcher, request};

#[tokio::test]
async fn the_launcher_spawner_asks_the_launcher_to_kill_a_holder() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("launcher.sock");
    let sent = fake_launcher(&socket, r#"{"ok":true,"killed":true}"#);

    LauncherSpawner::new(socket, "/work".into())
        .kill_holder("s_0123456789abcdef")
        .await
        .unwrap();

    let sent = sent.await.unwrap();

    assert_eq!(sent["op"], "kill_holder");
    assert_eq!(sent["session"], "s_0123456789abcdef");
}

#[tokio::test]
async fn the_direct_spawner_kills_a_holder_that_runs() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let spawner = direct(root.path(), state.path());
    let handle = spawner
        .spawn_holder(request("s_00000000000000cc"))
        .await
        .unwrap();

    spawner.kill_holder("s_00000000000000cc").await.unwrap();
    spawner.kill_holder("s_00000000000000dd").await.unwrap();

    for _ in 0..100 {
        if UnixStream::connect(&handle.socket).is_err() {
            return;
        }

        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    panic!("the holder still listens");
}

#[tokio::test]
async fn the_launcher_spawner_closes_a_session_with_a_removing_kill() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("launcher.sock");
    let sent = fake_launcher(&socket, r#"{"ok":true,"killed":false}"#);

    LauncherSpawner::new(socket, "/work".into())
        .close_session("s_0123456789abcdef")
        .await
        .unwrap();

    let sent = sent.await.unwrap();

    assert_eq!(sent["op"], "kill_holder");
    assert_eq!(sent["session"], "s_0123456789abcdef");
    assert_eq!(sent["remove"], true);
}

#[tokio::test]
async fn the_direct_spawner_closes_a_session_and_removes_its_session_dir() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let spawner = direct(root.path(), state.path());
    let handle = spawner
        .spawn_holder(request("s_00000000000000ee"))
        .await
        .unwrap();
    let session_dir = state.path().join("sessions/s_00000000000000ee");
    let scratch = state.path().join("scratch/s_00000000000000ee");

    assert!(session_dir.join("hold.log").exists());
    assert!(scratch.exists());

    spawner.close_session("s_00000000000000ee").await.unwrap();
    spawner.close_session("s_00000000000000ff").await.unwrap();

    assert!(UnixStream::connect(&handle.socket).is_err());
    assert!(!session_dir.exists());
    assert!(scratch.exists());
}
