//! Shared helpers: a daemon on a random port with a known owner password,
//! an HTTP client for login and a WebSocket client speaking the wire.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use dune_daemon::agents::{SessionManager, SessionTimings, Spawner};
use dune_daemon::auth::hash_password;
use dune_daemon::config::{ServerConfig, ServiceConfig};
use dune_daemon::hub::Hub;
use dune_daemon::limits::Limits;
use dune_daemon::server;
use dune_store::{Store, owner};
use tempfile::TempDir;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderValue, Request};

#[macro_use]
mod forward;
pub mod delete_doubles;
pub mod engines_env;
pub mod envs_env;
pub mod fixtures;
pub mod init_env;
pub mod intruder;
pub mod mcp_env;
pub mod projects_env;
pub mod quota_env;
pub mod quota_store;
mod rejects;
pub mod restart_env;
pub mod sessions_doubles;
pub mod sessions_env;
pub mod spawner_env;
pub mod worktree_env;
mod ws_client;

#[allow(unused_imports)]
pub use rejects::{rejected, rejected_status};

pub use mcp_env::test_services;
pub use ws_client::WsClient;

pub const PASSWORD: &str = "correct horse";
pub const ALLOWED_ORIGIN: &str = "https://dune.example";

pub struct TestServer {
    pub addr: SocketAddr,
    /// The server's event hub, to publish events from a test.
    pub hub: Hub,
    /// The server's session tasks, to count the live ones.
    pub sessions: Arc<SessionManager>,
    /// The MCP socket the server listens on (once it has a spawner).
    pub mcp_socket: PathBuf,
    http: reqwest::Client,
    stop: Option<oneshot::Sender<()>>,
    serve: Option<JoinHandle<anyhow::Result<()>>>,
    _dir: TempDir,
}

/// How a test server starts.
pub struct Setup {
    pub fixtures: bool,
    pub with_owner: bool,
    pub limits: Limits,
    /// How often the fixtures script publishes; `None` keeps the default.
    pub fixtures_tick: Option<Duration>,
    /// How agents start; `None` runs without agents.
    pub spawner: Option<Arc<dyn Spawner>>,
    /// Engine profile rows written to the store before the server starts.
    pub profiles: Vec<dune_store::profiles::ProfileRow>,
    pub sessions: SessionTimings,
    pub services: ServiceConfig,
}

impl Default for Setup {
    fn default() -> Setup {
        Setup {
            fixtures: false,
            with_owner: true,
            limits: Limits::default(),
            fixtures_tick: None,
            spawner: None,
            profiles: Vec::new(),
            sessions: SessionTimings::default(),
            services: test_services(),
        }
    }
}

pub async fn start(fixtures: bool) -> TestServer {
    start_with(Setup {
        fixtures,
        ..Setup::default()
    })
    .await
}

/// A server whose database has no owner password yet.
pub async fn start_without_owner() -> TestServer {
    start_with(Setup {
        with_owner: false,
        ..Setup::default()
    })
    .await
}

/// A server with an owner password and the given limits.
pub async fn start_with_limits(limits: Limits) -> TestServer {
    start_with(Setup {
        limits,
        ..Setup::default()
    })
    .await
}

pub async fn start_with(setup: Setup) -> TestServer {
    start_in(tempfile::tempdir().unwrap(), setup).await
}

/// A server on the data directory `dir` (a fresh one, or one an earlier server used).
pub async fn start_in(dir: TempDir, setup: Setup) -> TestServer {
    let data_dir: PathBuf = dir.path().to_owned();
    let store = Store::open(&data_dir.join("dune.db")).unwrap();

    if setup.with_owner {
        let hash = hash_password(PASSWORD).unwrap();

        store
            .write(move |tx| owner::set_password_hash(tx, &hash, 1))
            .await
            .unwrap();
    }

    for profile in setup.profiles {
        store
            .write(move |tx| dune_store::profiles::insert_profile(tx, &profile))
            .await
            .unwrap();
    }

    drop(store);

    let mut config = test_config(data_dir, setup.fixtures, setup.limits);

    config.spawner = setup.spawner;
    config.sessions = setup.sessions;
    config.services = setup.services;

    if let Some(tick) = setup.fixtures_tick {
        config.fixtures_tick = tick;
    }

    let mcp_socket = config.services.socket_path(&config.data_dir);
    let (stop, stopped) = oneshot::channel::<()>();
    let bound = server::start(config, async {
        let _ = stopped.await;
    })
    .await
    .unwrap();

    TestServer {
        addr: bound.addr,
        hub: bound.hub,
        sessions: bound.sessions,
        mcp_socket,
        http: reqwest::Client::new(),
        stop: Some(stop),
        serve: Some(tokio::spawn(bound.serve)),
        _dir: dir,
    }
}

/// The configuration of a test server on a random loopback port.
pub fn test_config(data_dir: PathBuf, fixtures: bool, limits: Limits) -> ServerConfig {
    ServerConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        data_dir,
        fixtures,
        allowed_origins: vec![ALLOWED_ORIGIN.to_owned()],
        insecure_http: false,
        fixtures_tick: Duration::from_millis(50),
        owner_password: None,
        limits,
        spawner: None,
        sessions: SessionTimings::default(),
        services: test_services(),
    }
}

impl TestServer {
    /// Starts a graceful shutdown and waits until the server has exited.
    pub async fn shut_down(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }

        if let Some(serve) = self.serve.take() {
            serve.await.unwrap().unwrap();
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self._dir.path().join("dune.db")
    }

    pub async fn post_login(&self, body: String) -> reqwest::Response {
        self.http
            .post(format!("http://{}/v1/auth/login", self.addr))
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .unwrap()
    }

    pub async fn login_response(&self, password: &str, device_name: &str) -> reqwest::Response {
        let body = serde_json::json!({ "password": password, "device_name": device_name });

        self.post_login(body.to_string()).await
    }

    /// Logs in a new device; returns `(device_id, token)`.
    pub async fn login_device(&self, device_name: &str) -> (String, String) {
        let response = self.login_response(PASSWORD, device_name).await;

        assert_eq!(response.status(), 200);
        let cookie = response.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .to_owned();

        let token = cookie
            .split(';')
            .next()
            .and_then(|pair| pair.strip_prefix("dune_device="))
            .unwrap()
            .to_owned();

        let body: serde_json::Value = response.json().await.unwrap();

        (body["device_id"].as_str().unwrap().to_owned(), token)
    }

    pub async fn login(&self, device_name: &str) -> String {
        self.login_device(device_name).await.1
    }

    /// A WebSocket upgrade request for `/v1/ws` without credentials.
    pub fn ws_request(&self) -> Request<()> {
        format!("ws://{}/v1/ws", self.addr)
            .into_client_request()
            .unwrap()
    }

    pub async fn try_ws(&self, request: Request<()>) -> Result<WsClient, tungstenite::Error> {
        let (stream, _) = tokio_tungstenite::connect_async(request).await?;

        Ok(WsClient::new(stream))
    }

    /// A greeted session, retrying while the server refuses the upgrade or
    /// closes the session at once (a full cap), until `within` has passed.
    pub async fn ws_when_free(&self, token: &str, within: Duration) -> WsClient {
        let deadline = tokio::time::Instant::now() + within;

        loop {
            if let Ok(mut client) = self.try_ws(with_bearer(self.ws_request(), token)).await
                && client.try_hello().await
            {
                return client;
            }

            assert!(
                tokio::time::Instant::now() < deadline,
                "no session slot came free within {within:?}"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    pub async fn ws(&self, token: &str) -> WsClient {
        self.try_ws(with_bearer(self.ws_request(), token))
            .await
            .unwrap()
    }
}

pub fn with_bearer(mut request: Request<()>, token: &str) -> Request<()> {
    let value = HeaderValue::from_str(&format!("Bearer {token}")).unwrap();

    request.headers_mut().insert("authorization", value);
    request
}
