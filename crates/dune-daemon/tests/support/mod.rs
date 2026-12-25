//! Shared helpers: a daemon on a random port with a known owner password,
//! an HTTP client for login and a WebSocket client speaking the wire.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use dune_daemon::auth::hash_password;
use dune_daemon::config::ServerConfig;
use dune_daemon::limits::Limits;
use dune_daemon::server;
use dune_proto::{ClientFrame, Command, CommandFrame, Envelope, Hello, Welcome};
use dune_store::{Store, owner};
use futures_util::{SinkExt, StreamExt};
use tempfile::TempDir;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderValue, Request};
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

pub mod fixtures;

pub const PASSWORD: &str = "correct horse";
pub const ALLOWED_ORIGIN: &str = "https://dune.example";
const TIMEOUT: Duration = Duration::from_secs(5);

pub struct TestServer {
    pub addr: SocketAddr,
    http: reqwest::Client,
    _dir: TempDir,
}

pub async fn start(fixtures: bool) -> TestServer {
    start_with_owner(fixtures, true, Limits::default()).await
}

/// A server whose database has no owner password yet.
pub async fn start_without_owner() -> TestServer {
    start_with_owner(false, false, Limits::default()).await
}

/// A server with an owner password and the given limits.
pub async fn start_with_limits(limits: Limits) -> TestServer {
    start_with_owner(false, true, limits).await
}

async fn start_with_owner(fixtures: bool, with_owner: bool, limits: Limits) -> TestServer {
    let dir = tempfile::tempdir().unwrap();
    let data_dir: PathBuf = dir.path().to_owned();
    let store = Store::open(&data_dir.join("dune.db")).unwrap();

    if with_owner {
        let hash = hash_password(PASSWORD).unwrap();

        store
            .write(move |tx| owner::set_password_hash(tx, &hash, 1))
            .await
            .unwrap();
    }
    drop(store);

    let config = ServerConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        data_dir,
        fixtures,
        allowed_origins: vec![ALLOWED_ORIGIN.to_owned()],
        insecure_http: false,
        fixtures_tick: Duration::from_millis(50),
        owner_password: None,
        limits,
    };
    let (addr, serve) = server::bind(config).await.unwrap();

    tokio::spawn(serve);

    TestServer {
        addr,
        http: reqwest::Client::new(),
        _dir: dir,
    }
}

impl TestServer {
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

        Ok(WsClient { stream })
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

/// HTTP status of a rejected upgrade.
pub fn rejected_status(result: Result<WsClient, tungstenite::Error>) -> u16 {
    rejected(result).0
}

/// HTTP status, JSON body and `Retry-After` of a rejected upgrade.
pub fn rejected(
    result: Result<WsClient, tungstenite::Error>,
) -> (u16, serde_json::Value, Option<String>) {
    match result {
        Err(tungstenite::Error::Http(response)) => {
            let body = response
                .body()
                .as_deref()
                .and_then(|body| serde_json::from_slice(body).ok())
                .unwrap_or_default();

            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);

            (response.status().as_u16(), body, retry_after)
        }
        Err(other) => panic!("unexpected error: {other}"),
        Ok(_) => panic!("upgrade unexpectedly succeeded"),
    }
}

pub struct WsClient {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl WsClient {
    pub async fn send_text(&mut self, text: String) {
        self.stream.send(Message::text(text)).await.unwrap();
    }

    pub async fn send_frame(&mut self, frame: &ClientFrame) {
        self.send_text(serde_json::to_string(frame).unwrap()).await;
    }

    pub async fn send_hello(&mut self, protocol: u32, resume_from: Option<u64>) {
        self.send_hello_resuming(protocol, resume_from, None).await;
    }

    async fn send_hello_resuming(
        &mut self,
        protocol: u32,
        resume_from: Option<u64>,
        resume_run: Option<&str>,
    ) {
        let hello = Hello {
            protocol,
            client: "test".into(),
            resume_from,
            resume_run: resume_run.map(str::to_owned),
        };

        self.send_frame(&ClientFrame::Hello(hello)).await;
    }

    pub async fn hello(&mut self, resume_from: Option<u64>) -> Welcome {
        self.resume(resume_from, None).await
    }

    /// Sends `hello` resuming after `resume_from` of the run `resume_run`.
    pub async fn resume(&mut self, resume_from: Option<u64>, resume_run: Option<&str>) -> Welcome {
        self.send_hello_resuming(dune_proto::PROTOCOL_MAX, resume_from, resume_run)
            .await;

        serde_json::from_str(&self.next_text().await).unwrap()
    }

    /// Sends a command and returns the reply of its `result` event, skipping
    /// any other event that arrives first.
    pub async fn request(&mut self, id: &str, command: Command) -> dune_proto::Reply {
        self.send_command(id, command).await;

        loop {
            if let dune_proto::Event::Result(data) = self.next_envelope().await.event {
                assert_eq!(data.id, id);

                return data.reply;
            }
        }
    }

    pub async fn send_command(&mut self, id: &str, command: Command) {
        let frame = CommandFrame {
            id: id.to_owned(),
            command,
        };

        self.send_frame(&ClientFrame::Command(frame)).await;
    }

    /// Next frame that is not a ping or pong.
    pub async fn next_message(&mut self) -> Message {
        loop {
            let next = tokio::time::timeout(TIMEOUT, self.stream.next())
                .await
                .expect("timed out waiting for a frame")
                .expect("stream ended")
                .expect("websocket error");

            if !matches!(next, Message::Ping(_) | Message::Pong(_)) {
                return next;
            }
        }
    }

    pub async fn next_text(&mut self) -> String {
        match self.next_message().await {
            Message::Text(text) => text.as_str().to_owned(),
            other => panic!("expected text, got {other:?}"),
        }
    }

    pub async fn next_envelope(&mut self) -> Envelope {
        serde_json::from_str(&self.next_text().await).unwrap()
    }

    /// Waits for the server's close frame and returns its code.
    pub async fn close_code(&mut self, within: Duration) -> u16 {
        let next = tokio::time::timeout(within, self.stream.next())
            .await
            .expect("timed out waiting for close");

        match next {
            Some(Ok(Message::Close(Some(frame)))) => u16::from(frame.code),
            other => panic!("expected a close frame, got {other:?}"),
        }
    }
}
