//! Configuration through environment variables, checked on the real binary.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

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

async fn spawn(args: &[&str], env: &[(&str, &str)], log: Option<&std::path::Path>) -> Dune {
    let port = free_port();
    let mut command = Command::new(env!("CARGO_BIN_EXE_dune"));

    command
        .arg("serve")
        .args(args)
        .env_remove("DUNE_LISTEN")
        .stderr(Stdio::null())
        // tracing writes its log to stdout.
        .stdout(match log {
            Some(path) => Stdio::from(std::fs::File::create(path).unwrap()),
            None => Stdio::null(),
        });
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

fn token_of(cookie: &str) -> String {
    cookie
        .split(';')
        .next()
        .and_then(|pair| pair.strip_prefix("dune_device="))
        .unwrap()
        .to_owned()
}

/// Whether a WebSocket upgrade with this token and origin succeeds.
async fn ws_connects(port: u16, token: &str, origin: &str) -> bool {
    let mut request = format!("ws://127.0.0.1:{port}/v1/ws")
        .into_client_request()
        .unwrap();

    request
        .headers_mut()
        .insert("authorization", format!("Bearer {token}").parse().unwrap());
    request
        .headers_mut()
        .insert("origin", origin.parse().unwrap());

    tokio_tungstenite::connect_async(request).await.is_ok()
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
    let booted = boot(&[
        ("DUNE_INSECURE_HTTP", "true"),
        ("DUNE_FIXTURES", "true"),
        ("DUNE_FIXTURES_TICK_MS", "50"),
        (
            "DUNE_ALLOWED_ORIGINS",
            "https://a.example,https://b.example",
        ),
    ])
    .await;

    assert!(
        !booted.cookie.contains("Secure"),
        "insecure mode ignored: {}",
        booted.cookie
    );
    assert!(booted.dir.path().join("data/dune.db").exists());
    assert!(booted.log.contains("--fixtures"), "DUNE_FIXTURES ignored");

    for (origin, allowed) in [("https://b.example", true), ("https://evil.example", false)] {
        let connected = ws_connects(booted.dune.port, &booted.token, origin).await;

        assert_eq!(connected, allowed, "origin {origin}");
    }
}

#[test]
fn an_invalid_tick_variable_stops_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["serve", "--listen", "127.0.0.1:0", "--data-dir"])
        .arg(dir.path())
        .env("DUNE_FIXTURES_TICK_MS", "not-a-number")
        .stderr(Stdio::null())
        .status()
        .unwrap();

    assert!(!status.success());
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
        None,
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

/// A dune started by `boot`, logged in once.
struct Booted {
    dune: Dune,
    cookie: String,
    log: String,
    token: String,
    dir: tempfile::TempDir,
}

/// Starts dune with `env` and a password and logs in.
async fn boot(env: &[(&str, &str)]) -> Booted {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("stdout.log");
    let data_dir = dir.path().join("data");
    let mut all = vec![
        ("DUNE_LISTEN", "127.0.0.1:{port}"),
        ("DUNE_DATA_DIR", data_dir.to_str().unwrap()),
        ("DUNE_SERVER_PASSWORD", "env password"),
    ];

    all.extend_from_slice(env);
    let dune = spawn(&[], &all, Some(&log)).await;
    let response = login(dune.port, "env password").await;

    assert_eq!(response.status(), 200);
    let cookie = response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .to_owned();

    let token = token_of(&cookie);

    Booted {
        dune,
        cookie,
        log: std::fs::read_to_string(&log).unwrap(),
        token,
        dir,
    }
}

#[tokio::test]
async fn boolean_variables_accept_common_spellings() {
    for (value, on) in [
        ("1", true),
        ("YES", true),
        ("On", true),
        ("TRUE", true),
        ("0", false),
        ("no", false),
        ("OFF", false),
        ("False", false),
    ] {
        let booted = boot(&[("DUNE_INSECURE_HTTP", value), ("DUNE_FIXTURES", value)]).await;

        assert_eq!(
            !booted.cookie.contains("Secure"),
            on,
            "DUNE_INSECURE_HTTP={value}"
        );
        assert_eq!(
            booted.log.contains("--fixtures"),
            on,
            "DUNE_FIXTURES={value}"
        );
    }
}

#[tokio::test]
async fn allowed_origins_are_trimmed_and_empty_entries_ignored() {
    let booted = boot(&[(
        "DUNE_ALLOWED_ORIGINS",
        " https://a.example , ,https://b.example ,",
    )])
    .await;

    for (origin, allowed) in [
        ("https://a.example", true),
        ("https://b.example", true),
        ("https://evil.example", false),
    ] {
        let connected = ws_connects(booted.dune.port, &booted.token, origin).await;

        assert_eq!(connected, allowed, "origin {origin}");
    }
}
