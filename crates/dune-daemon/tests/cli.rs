#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use dune_daemon::agents::SessionTimings;
use dune_daemon::auth::verify_password;
use dune_daemon::config::ServerConfig;
use dune_daemon::server;
use dune_store::{Store, owner};

fn set_password(data_dir: &std::path::Path, input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["owner", "set-password", "--stdin", "--data-dir"])
        .arg(data_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();

    child.wait_with_output().unwrap()
}

#[test]
fn set_password_from_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let output = set_password(dir.path(), "smoke-test-pw\n");

    assert!(output.status.success(), "{output:?}");
    let store = Store::open(&dir.path().join("dune.db")).unwrap();
    let reader = store.reader().unwrap();
    let hash = owner::password_hash(&reader).unwrap().unwrap();

    assert!(verify_password("smoke-test-pw", &hash));
}

#[test]
fn set_password_from_stdin_rejects_an_empty_line() {
    let dir = tempfile::tempdir().unwrap();
    let output = set_password(dir.path(), "\n");

    assert!(!output.status.success());
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn set_password_creates_a_private_data_dir() {
    let dir = tempfile::tempdir().unwrap();
    let data_dir = dir.path().join("new").join("dune");
    let output = set_password(&data_dir, "smoke-test-pw\n");

    assert!(output.status.success(), "{output:?}");
    assert_eq!(mode(&data_dir), 0o700);
    assert_eq!(mode(&data_dir.join("dune.db")) & 0o077, 0);
}

#[tokio::test]
async fn serve_creates_a_private_data_dir() {
    let dir = tempfile::tempdir().unwrap();
    let data_dir = dir.path().join("new").join("dune");
    let config = ServerConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        data_dir: data_dir.clone(),
        fixtures: false,
        allowed_origins: Vec::new(),
        insecure_http: false,
        fixtures_tick: Duration::from_millis(50),
        owner_password: None,
        limits: dune_daemon::limits::Limits::default(),
        spawner: None,
        sessions: SessionTimings::default(),
        services: Default::default(),
    };

    drop(server::bind(config).await.unwrap());

    assert_eq!(mode(&data_dir), 0o700);
    assert_eq!(mode(&data_dir.join("dune.db")) & 0o077, 0);
}

#[test]
fn serve_refuses_a_duration_over_one_day_at_start() {
    let dir = tempfile::tempdir().unwrap();

    for flag in [
        "--ws-ping-interval-ms=18446744073709551615",
        "--ws-hello-timeout-ms=86400001",
        "--fixtures-tick-ms=86400001",
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_dune"))
            .args(["serve", "--listen", "127.0.0.1:0", flag, "--data-dir"])
            .arg(dir.path())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();

        let deadline = std::time::Instant::now() + Duration::from_secs(10);

        // An accepted value starts the server: stop it instead of hanging.
        while child.try_wait().unwrap().is_none() {
            if std::time::Instant::now() > deadline {
                child.kill().unwrap();
            }

            std::thread::sleep(Duration::from_millis(20));
        }

        let output = child.wait_with_output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);

        assert!(!output.status.success(), "{flag} was accepted");
        assert!(stderr.contains("invalid value"), "{flag}: {stderr}");
    }
}
