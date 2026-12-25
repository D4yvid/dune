// Adapted from moe (crates/moe-acp/src/lib.rs), AGPL-3.0-only.
//! The ACP calls built on `request`: opening, prompting, steering and cancelling a session.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use super::rpc::flat;
use super::{AcpClient, AcpError, Reply};

impl AcpClient {
    /// `initialize`, then `session/load` (an agent that supports it, with `meta.resume` set) or
    /// `session/new`; returns the agent's session id. An agent that does not answer within
    /// `limit` is killed.
    pub async fn open_session(
        &self,
        cwd: &Path,
        mcp_servers: Vec<Value>,
        meta: Value,
        limit: Duration,
    ) -> Result<String, AcpError> {
        match tokio::time::timeout(limit, self.open(cwd, mcp_servers, meta)).await {
            Ok(opened) => opened,
            Err(_) => {
                tracing::warn!(limit = ?limit, "agent did not answer while opening");
                self.kill();

                Err(AcpError::Timeout(limit))
            }
        }
    }

    async fn open(
        &self,
        cwd: &Path,
        mcp_servers: Vec<Value>,
        meta: Value,
    ) -> Result<String, AcpError> {
        let cwd = cwd.to_string_lossy();
        let capabilities =
            json!({"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false});

        let init = flat(self.request(
            "initialize",
            json!({
                "protocolVersion": 1,
                "clientCapabilities": capabilities,
                "clientInfo": {"name": "dune", "version": env!("CARGO_PKG_VERSION")},
            }),
        ))
        .await?;

        let can_load = init["agentCapabilities"]["loadSession"] == true;

        if let (true, Some(id)) = (can_load, meta["resume"].as_str()) {
            flat(self.request(
                "session/load",
                json!({"sessionId": id, "cwd": cwd, "mcpServers": mcp_servers}),
            ))
            .await?;

            return Ok(id.to_owned());
        }

        let created = flat(self.request(
            "session/new",
            json!({"cwd": cwd, "mcpServers": mcp_servers, "_meta": {"dune": meta}}),
        ))
        .await?;

        created["sessionId"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| AcpError::Protocol("session/new returned no sessionId".to_owned()))
    }

    /// `session/prompt`; resolves when the turn ends with `{stopReason, usage?}`.
    pub fn prompt(&self, session_id: &str, blocks: Vec<Value>, meta: Value) -> Reply {
        self.prompt_tracked(session_id, blocks, meta).1
    }

    /// [`prompt`](Self::prompt), with its JSON-RPC request id: a response that comes back as an
    /// [`AcpEvent::Orphan`](super::AcpEvent::Orphan) after a re-attach can be matched with it.
    pub fn prompt_tracked(
        &self,
        session_id: &str,
        blocks: Vec<Value>,
        meta: Value,
    ) -> (u64, Reply) {
        self.inner.request_tracked(
            "session/prompt",
            json!({"sessionId": session_id, "prompt": blocks, "_meta": {"dune": meta}}),
        )
    }

    /// `_dune/steer`: `blocks` join the running turn.
    pub fn steer(&self, session_id: &str, blocks: &[Value], message_index: u64) -> Reply {
        self.request(
            "_dune/steer",
            json!({"sessionId": session_id, "prompt": blocks, "messageIndex": message_index}),
        )
    }

    pub fn cancel(&self, session_id: &str) {
        self.notify("session/cancel", json!({"sessionId": session_id}));
    }
}
