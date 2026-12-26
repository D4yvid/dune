//! The launcher spawner's engine calls against a launcher stand-in that streams lines.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use dune_daemon::agents::{EngineAction, LauncherSpawner, SpawnError, Spawner};
use tokio::sync::mpsc;

/// A launcher stand-in that reads one request line, writes `lines`, and sends the request on.
fn streaming_launcher(
    socket: &Path,
    lines: &'static [&'static str],
) -> tokio::sync::oneshot::Receiver<serde_json::Value> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    let listener = tokio::net::UnixListener::bind(socket).unwrap();
    let (sent, received) = tokio::sync::oneshot::channel();

    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = BufReader::new(stream);
        let mut request = String::new();

        stream.read_line(&mut request).await.unwrap();

        for line in lines {
            stream
                .get_mut()
                .write_all(format!("{line}\n").as_bytes())
                .await
                .unwrap();
        }

        let _ = sent.send(serde_json::from_str(&request).unwrap());
    });

    received
}

#[tokio::test]
async fn the_launcher_spawner_streams_progress_and_ends_on_done() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("launcher.sock");
    let request = streaming_launcher(
        &socket,
        &[
            r#"{"progress":"copying path"}"#,
            r#"{"progress":"building","skipped":4}"#,
            r#"{"ok":true,"done":true}"#,
        ],
    );
    let spawner = LauncherSpawner::new(socket, dir.path().to_owned());
    let (lines, mut received) = mpsc::channel(64);

    assert!(spawner.manages_engines());
    spawner
        .engine_action("codex", EngineAction::Update, lines)
        .await
        .unwrap();

    let first = received.recv().await.unwrap();
    let second = received.recv().await.unwrap();

    assert_eq!((first.line.as_str(), first.skipped), ("copying path", 0));
    assert_eq!((second.line.as_str(), second.skipped), ("building", 4));
    assert_eq!(received.recv().await, None);

    let request = request.await.unwrap();

    assert_eq!(request["op"], "engine");
    assert_eq!(request["engine"], "codex");
    assert_eq!(request["action"], "update");
}

#[tokio::test]
async fn the_launcher_spawner_maps_an_error_reply() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("launcher.sock");
    let _request = streaming_launcher(
        &socket,
        &[r#"{"ok":false,"error":"conflict","message":"an engine install is running"}"#],
    );
    let spawner = LauncherSpawner::new(socket, dir.path().to_owned());
    let (lines, _received) = mpsc::channel(64);
    let error = spawner
        .engine_action("codex", EngineAction::Install, lines)
        .await
        .unwrap_err();

    assert_eq!(
        error,
        SpawnError::Conflict("an engine install is running".to_owned())
    );
}
