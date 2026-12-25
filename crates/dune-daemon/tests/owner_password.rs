//! `ServerConfig::owner_password`: the environment-provided owner password.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::net::SocketAddr;
use std::time::Duration;

use dune_daemon::config::ServerConfig;
use dune_daemon::server;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

struct Running {
    addr: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<anyhow::Result<()>>,
}

impl Running {
    /// Stops the server and waits until it released the store.
    async fn stop(self) {
        self.stop.send(()).unwrap();
        self.task.await.unwrap().unwrap();
    }
}

async fn start(data_dir: &std::path::Path, password: &str) -> Running {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();

    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
    let config = ServerConfig {
        listen: addr,
        data_dir: data_dir.to_owned(),
        fixtures: false,
        allowed_origins: Vec::new(),
        insecure_http: false,
        fixtures_tick: Duration::from_millis(50),
        owner_password: Some(password.to_owned()),
        limits: dune_daemon::limits::Limits::default(),
    };

    let (stop, rx) = oneshot::channel::<()>();
    let task = tokio::spawn(server::run(config, async move {
        let _ = rx.await;
    }));

    for _ in 0..100 {
        if tokio::net::TcpStream::connect(addr).await.is_ok() {
            break;
        }

        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    Running { addr, stop, task }
}

async fn login_status(addr: SocketAddr, password: &str) -> u16 {
    reqwest::Client::new()
        .post(format!("http://{addr}/v1/auth/login"))
        .json(&serde_json::json!({ "password": password, "device_name": "env" }))
        .send()
        .await
        .unwrap()
        .status()
        .as_u16()
}

#[tokio::test]
async fn environment_password_is_applied_and_replaced_on_restart() {
    let dir = tempfile::tempdir().unwrap();
    let first = start(dir.path(), "first password").await;

    assert_eq!(login_status(first.addr, "first password").await, 200);
    first.stop().await;

    let same = start(dir.path(), "first password").await;

    assert_eq!(login_status(same.addr, "first password").await, 200);
    same.stop().await;

    let second = start(dir.path(), "second password").await;

    assert_eq!(login_status(second.addr, "first password").await, 401);
    assert_eq!(login_status(second.addr, "second password").await, 200);
    second.stop().await;
}

#[tokio::test]
async fn an_environment_password_skips_the_no_owner_hash() {
    let dir = tempfile::tempdir().unwrap();
    let running = start(dir.path(), "env password").await;

    // The owner exists once the server listens: nothing may have started
    // the hash that logins without an owner verify against.
    tokio::time::sleep(Duration::from_millis(200)).await;

    assert!(!dune_daemon::auth::no_owner_hash_started());
    running.stop().await;
}
