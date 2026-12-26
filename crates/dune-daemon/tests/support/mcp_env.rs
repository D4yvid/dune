//! Helpers for the MCP socket tests: a raw client of the daemon's socket and servers with
//! custom service settings.
#![allow(dead_code, clippy::unwrap_used)]

use std::path::Path;
use std::time::Duration;

use dune_daemon::config::ServiceConfig;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};

use super::sessions_env::{
    Env, agent_texts, connect, fake_profile, prompt, spawner, start, transcript, turn_end,
};
use super::{Setup, start_in};

/// How long a test waits for the daemon to answer or close.
const WAIT: Duration = Duration::from_secs(10);

/// The service settings of a test server: agents run the test build's `dune mcp`.
pub fn test_services() -> ServiceConfig {
    ServiceConfig {
        dune_bin: env!("CARGO_BIN_EXE_dune").into(),
        ..ServiceConfig::default()
    }
}

/// A server with the fake profile, a direct spawner and the service settings `services`.
pub async fn env_with_services(services: ServiceConfig) -> Env {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let setup = Setup {
        spawner: Some(std::sync::Arc::new(spawner(root.path(), state.path()))),
        profiles: vec![fake_profile()],
        services,
        ..Setup::default()
    };
    let server = start_in(tempfile::tempdir().unwrap(), setup).await;

    connect(server, root, state).await
}

/// Sends `text` to the session and returns every agent message so far, once the turn ended.
pub async fn says(env: &mut Env, id: &str, text: &str) -> Vec<String> {
    prompt(&mut env.client, id, text).await;
    turn_end(&mut env.client).await;

    agent_texts(&transcript(&mut env.client, id).await)
}

/// A started session past its first turn: that prompt carries the harness instructions, so the
/// fake's words only work from the second one.
pub async fn idle_session(env: &mut Env) -> String {
    let id = start(&mut env.client, Some("hi")).await.id;

    turn_end(&mut env.client).await;

    id
}

/// A connection to the daemon's MCP socket.
pub struct Wire {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

impl Wire {
    pub async fn connect(socket: &Path) -> Wire {
        let stream = UnixStream::connect(socket).await.unwrap();
        let (reader, writer) = stream.into_split();

        Wire {
            reader: BufReader::new(reader),
            writer,
        }
    }

    pub async fn send_line(&mut self, line: &str) {
        self.writer
            .write_all(format!("{line}\n").as_bytes())
            .await
            .unwrap();
    }

    /// Writes `bytes`; `false` when the daemon has closed the connection.
    pub async fn try_write(&mut self, bytes: &[u8]) -> bool {
        self.writer.write_all(bytes).await.is_ok()
    }

    pub async fn send(&mut self, message: &Value) {
        self.send_line(&message.to_string()).await;
    }

    /// The next line as JSON; `None` once the daemon closed the connection.
    pub async fn read(&mut self) -> Option<Value> {
        let mut line = String::new();
        let read = tokio::time::timeout(WAIT, self.reader.read_line(&mut line))
            .await
            .expect("the daemon neither answered nor closed");

        match read {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(serde_json::from_str(&line).unwrap()),
        }
    }

    /// Presents `token`; the daemon's answer.
    pub async fn hello(&mut self, token: &str) -> Value {
        self.send(&json!({"v": 1, "token": token})).await;

        self.read().await.unwrap()
    }
}

/// The `DUNE_MCP_TOKEN` the last `mcp-env` turn in `texts` reported. The fake's chunks of one
/// turn arrive as one message: `mcp-env: A=1mcp-env: B=2`.
pub fn token_of(texts: &[String]) -> String {
    texts
        .iter()
        .rev()
        .flat_map(|text| text.rsplit("mcp-env: "))
        .find_map(|entry| entry.strip_prefix("DUNE_MCP_TOKEN=").map(str::to_owned))
        .unwrap_or_else(|| panic!("no token in {texts:?}"))
}
