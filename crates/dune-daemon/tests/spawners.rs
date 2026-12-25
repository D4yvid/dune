//! The spawner backends: the launcher's replies map to wire errors, and the direct spawner starts
//! a real holder.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::os::unix::net::UnixStream;
use std::path::Path;

use dune_daemon::agents::{DirectSpawner, HolderRequest, LauncherSpawner, SpawnError, Spawner};
use dune_launcher::protocol::EngineKind;
use dune_proto::ErrorCode;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;

/// A launcher stand-in that answers its first connection with `reply`, then sends the request it
/// read on the channel.
fn fake_launcher(
    socket: &Path,
    reply: &'static str,
) -> tokio::sync::oneshot::Receiver<serde_json::Value> {
    let listener = UnixListener::bind(socket).unwrap();
    let (sent, received) = tokio::sync::oneshot::channel();

    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = BufReader::new(stream);
        let mut line = String::new();

        stream.read_line(&mut line).await.unwrap();
        stream
            .get_mut()
            .write_all(format!("{reply}\n").as_bytes())
            .await
            .unwrap();

        let _ = sent.send(serde_json::from_str(&line).unwrap());
    });

    received
}

fn direct(root: &Path, state: &Path) -> DirectSpawner {
    DirectSpawner::new(
        root.to_owned(),
        state.to_owned(),
        env!("CARGO_BIN_EXE_dune").into(),
    )
}

fn request(session: &str) -> HolderRequest {
    HolderRequest {
        session: session.to_owned(),
        engine_argv: vec!["/bin/sh".into(), "-c".into(), "sleep 20".into()],
        engine_kind: EngineKind::Acp,
        project: None,
        account: None,
        env: BTreeMap::from([("DUNE_HOLD_IDLE_TTL".to_owned(), "1".to_owned())]),
    }
}

#[tokio::test]
async fn the_launcher_spawner_sends_the_request_and_returns_the_socket() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("launcher.sock");
    let sent = fake_launcher(&socket, r#"{"ok":true,"socket":"/run/h.sock","pid":7}"#);
    let handle = LauncherSpawner::new(socket, "/work".into())
        .spawn_holder(request("s_0123456789abcdef"))
        .await
        .unwrap();

    assert_eq!(handle.socket, Path::new("/run/h.sock"));
    assert_eq!(handle.cwd, Path::new("/work/scratch"));

    let sent = sent.await.unwrap();

    assert_eq!(sent["op"], "spawn_holder");
    assert_eq!(sent["v"], 1);
    assert_eq!(sent["engine_kind"], "acp");
}

#[tokio::test]
async fn launcher_errors_map_to_wire_codes() {
    let cases = [
        ("bad_request", ErrorCode::BadRequest),
        ("conflict", ErrorCode::Conflict),
        ("forbidden", ErrorCode::Forbidden),
        ("failed", ErrorCode::Internal),
    ];

    for (name, code) in cases {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("launcher.sock");
        let reply: &'static str = Box::leak(
            format!(r#"{{"ok":false,"error":"{name}","message":"no"}}"#).into_boxed_str(),
        );
        let _sent = fake_launcher(&socket, reply);
        let error = LauncherSpawner::new(socket, "/work".into())
            .create_project("alpha")
            .await
            .unwrap_err();

        assert_eq!(error.code(), code, "{name}");
    }
}

#[tokio::test]
async fn an_unreachable_launcher_is_an_internal_error() {
    let dir = tempfile::tempdir().unwrap();
    let spawner = LauncherSpawner::new(dir.path().join("missing.sock"), "/work".into());

    assert!(matches!(
        spawner.import_project(Path::new("/work/x")).await,
        Err(SpawnError::Internal(_))
    ));
}

#[tokio::test]
async fn the_direct_spawner_starts_a_holder_and_refuses_a_second_one() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let spawner = direct(root.path(), state.path());

    let handle = spawner
        .spawn_holder(request("s_0123456789abcdef"))
        .await
        .unwrap();

    assert!(UnixStream::connect(&handle.socket).is_ok());
    assert!(matches!(
        spawner.spawn_holder(request("s_0123456789abcdef")).await,
        Err(SpawnError::Conflict(_))
    ));
    assert!(matches!(
        spawner.spawn_holder(request("../nope")).await,
        Err(SpawnError::BadRequest(_))
    ));

    let mut unknown = request("s_fedcba9876543210");

    unknown.project = Some("missing".to_owned());

    assert!(matches!(
        spawner.spawn_holder(unknown).await,
        Err(SpawnError::BadRequest(_))
    ));
}

#[tokio::test]
async fn a_real_client_can_attach_right_after_the_readiness_probe() {
    let root = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let spawner = direct(root.path(), state.path());

    let mut fake = request("s_00000000000000aa");

    fake.engine_argv = vec!["dune".into(), "acp".into(), "fake".into()];

    let handle = spawner.spawn_holder(fake).await.unwrap();

    assert_eq!(handle.cwd, state.path().join("scratch/s_00000000000000aa"));

    let stream = tokio::net::UnixStream::connect(&handle.socket)
        .await
        .unwrap();
    let mut stream = BufReader::new(stream);

    stream
        .get_mut()
        .write_all(b"{\"dune_hold\":\"attach\",\"v\":1,\"from\":0}\n")
        .await
        .unwrap();

    let mut line = String::new();

    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        stream.read_line(&mut line),
    )
    .await
    .unwrap()
    .unwrap();

    assert!(line.contains("\"hello\""), "{line}");
}

#[tokio::test]
async fn a_cancelled_spawn_does_not_leave_the_holder_running() {
    use std::os::unix::fs::PermissionsExt;

    let bin = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    // A holder stand-in that never listens: `$5` is the session dir.
    let holder = bin.path().join("dune");

    std::fs::write(&holder, "#!/bin/sh\necho $$ > \"$5/pid\"\nsleep 30\n").unwrap();
    std::fs::set_permissions(&holder, std::fs::Permissions::from_mode(0o755)).unwrap();

    let spawner = DirectSpawner::new(bin.path().to_owned(), state.path().to_owned(), holder);
    let cancelled = tokio::time::timeout(
        std::time::Duration::from_millis(500),
        spawner.spawn_holder(request("s_00000000000000bb")),
    )
    .await;

    assert!(cancelled.is_err(), "the spawn should still be waiting");

    let pid_file = state.path().join("sessions/s_00000000000000bb/pid");
    let pid = std::fs::read_to_string(pid_file).unwrap().trim().to_owned();
    let stat = format!("/proc/{pid}/stat");
    let alive = || {
        std::fs::read_to_string(&stat).is_ok_and(|text| !text.contains(") Z") && !text.is_empty())
    };

    for _ in 0..40 {
        if !alive() {
            return;
        }

        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    panic!("the holder {pid} is still running");
}

#[test]
fn the_launcher_spawner_knows_the_projects_root() {
    let spawner = LauncherSpawner::new("/run/l.sock".into(), "/work".into());

    assert_eq!(spawner.projects_root(), Some(Path::new("/work")));
}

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
