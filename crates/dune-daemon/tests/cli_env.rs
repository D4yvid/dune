//! Configuration through environment variables, checked on the real binary.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::{Child, Command, Stdio};
use std::time::Duration;

struct Dune {
    child: Child,
    port: u16,
}

impl Drop for Dune {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

async fn spawn(args: &[&str], env: &[(&str, &str)]) -> Dune {
    let port = free_port();
    let mut command = Command::new(env!("CARGO_BIN_EXE_dune"));

    command
        .arg("serve")
        .args(args)
        .env_remove("DUNE_LISTEN")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (key, value) in env {
        command.env(key, value.replace("{port}", &port.to_string()));
    }

    let child = command.spawn().unwrap();
    let dune = Dune { child, port };

    for _ in 0..100 {
        if tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .is_ok()
        {
            return dune;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    panic!("dune did not start");
}

async fn login(port: u16, password: &str) -> reqwest::Response {
    reqwest::Client::new()
        .post(format!("http://127.0.0.1:{port}/v1/auth/login"))
        .json(&serde_json::json!({ "password": password, "device_name": "env" }))
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn serve_reads_every_setting_from_the_environment() {
    let dir = tempfile::tempdir().unwrap();
    let data_dir = dir.path().to_str().unwrap();
    let dune = spawn(
        &[],
        &[
            ("DUNE_LISTEN", "127.0.0.1:{port}"),
            ("DUNE_DATA_DIR", data_dir),
            ("DUNE_INSECURE_HTTP", "true"),
            ("DUNE_FIXTURES", "true"),
            ("DUNE_FIXTURES_TICK_MS", "50"),
            (
                "DUNE_ALLOWED_ORIGINS",
                "https://a.example,https://b.example",
            ),
            ("DUNE_SERVER_PASSWORD", "env password"),
        ],
    )
    .await;
    let response = login(dune.port, "env password").await;
    let cookie = response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .to_owned();

    assert_eq!(response.status(), 200);
    assert!(
        !cookie.contains("Secure"),
        "insecure mode ignored: {cookie}"
    );
    assert!(dir.path().join("dune.db").exists());
}

#[tokio::test]
async fn password_file_wins_over_the_plain_variable() {
    let dir = tempfile::tempdir().unwrap();
    let secret = dir.path().join("secret");

    std::fs::write(&secret, "file password\n").unwrap();
    let dune = spawn(
        &[],
        &[
            ("DUNE_LISTEN", "127.0.0.1:{port}"),
            ("DUNE_DATA_DIR", dir.path().join("data").to_str().unwrap()),
            ("DUNE_SERVER_PASSWORD", "plain password"),
            ("DUNE_SERVER_PASSWORD_FILE", secret.to_str().unwrap()),
        ],
    )
    .await;

    assert_eq!(login(dune.port, "file password").await.status(), 200);
    assert_eq!(login(dune.port, "plain password").await.status(), 401);
}

#[tokio::test]
async fn flags_win_over_the_environment() {
    let dir = tempfile::tempdir().unwrap();
    let port = free_port().to_string();
    let listen = format!("127.0.0.1:{port}");
    let mut command = Command::new(env!("CARGO_BIN_EXE_dune"));
    let child = command
        .args(["serve", "--listen", &listen, "--data-dir"])
        .arg(dir.path())
        .env("DUNE_LISTEN", "127.0.0.1:1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let _dune = Dune {
        child,
        port: port.parse().unwrap(),
    };

    for _ in 0..100 {
        if tokio::net::TcpStream::connect(&listen).await.is_ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    panic!("the flag did not win over DUNE_LISTEN");
}

#[test]
fn an_empty_password_variable_stops_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["serve", "--listen", "127.0.0.1:0", "--data-dir"])
        .arg(dir.path())
        .env("DUNE_SERVER_PASSWORD", "")
        .stderr(Stdio::null())
        .status()
        .unwrap();

    assert!(!status.success());
}
