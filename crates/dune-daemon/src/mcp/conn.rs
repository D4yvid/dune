//! One MCP connection: the token handshake, then request and reply lines.

use std::io;
use std::time::Duration;

use dune_store::sessions::{self, SessionRow};
use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::net::unix::OwnedWriteHalf;
use tokio::sync::OwnedSemaphorePermit;

use super::reply::{LINE_MAX, tool_reply};
use super::token::token_hash;
use super::tools;
use crate::server::SharedState;

/// How long a reply may take to leave: a client that never reads is dropped.
const WRITE_LIMIT: Duration = Duration::from_secs(30);

/// The answer to a connection over the limit.
pub(super) const BUSY: &str =
    "{\"ok\":false,\"error\":\"busy\",\"message\":\"too many MCP connections\"}\n";

/// A line read from a client.
enum Line {
    Text(Vec<u8>),
    Eof,
    TooLong,
}

/// Serves `stream` until it closes. `_slot` is held for the connection's life.
pub(super) async fn serve(stream: UnixStream, state: SharedState, _slot: OwnedSemaphorePermit) {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let handshake = state.services.mcp_handshake;
    let session =
        match tokio::time::timeout(handshake, hello(&mut reader, &mut writer, &state)).await {
            Ok(Some(session)) => session,
            Ok(None) => return,
            Err(_) => {
                tracing::warn!("an MCP connection sent no token in time");

                return;
            }
        };

    tracing::debug!(session = %session.id, "an MCP connection opened");

    // The token is checked again on every request: closing the session ends it at once.
    let hash = session.mcp_token_hash.unwrap_or_default();

    requests(&mut reader, &mut writer, &state, &hash).await;
}

/// The handshake: the first line carries the token. `None` ends the connection.
async fn hello(
    reader: &mut (impl AsyncBufRead + Unpin),
    writer: &mut OwnedWriteHalf,
    state: &SharedState,
) -> Option<SessionRow> {
    let token = first_token(reader, writer).await?;

    match verify(state, &token).await {
        Ok(session) => {
            reply(writer, &json!({"ok": true})).await.ok()?;

            Some(session)
        }
        Err((code, message)) => {
            refuse(writer, code, message).await;

            None
        }
    }
}

/// The session `token` belongs to, or the refusal's code and message.
async fn verify(
    state: &SharedState,
    token: &str,
) -> Result<SessionRow, (&'static str, &'static str)> {
    match lookup(state, &token_hash(token)).await {
        Ok(Some(session)) => Ok(session),
        Ok(None) => {
            tracing::warn!("an MCP connection was refused: the token is not valid");

            Err(("forbidden", "the token is not valid"))
        }
        Err(error) => {
            tracing::error!(%error, "cannot look up an MCP token");

            Err(("unavailable", "the daemon cannot check the token"))
        }
    }
}

/// The token in the first line; a line that is none is refused.
async fn first_token(
    reader: &mut (impl AsyncBufRead + Unpin),
    writer: &mut OwnedWriteHalf,
) -> Option<String> {
    let bytes = match read_line(reader).await {
        Ok(Line::Text(bytes)) => bytes,
        Ok(Line::TooLong) => {
            refuse(writer, "bad_request", "the first line is too long").await;

            return None;
        }
        Ok(Line::Eof) | Err(_) => return None,
    };
    let token = token_of(&bytes);

    if token.is_none() {
        refuse(writer, "bad_request", "expected {\"v\":1,\"token\":...}").await;
    }

    token
}

fn token_of(bytes: &[u8]) -> Option<String> {
    let hello: Value = serde_json::from_slice(bytes).ok()?;

    if hello["v"].as_u64() != Some(1) {
        return None;
    }

    hello["token"]
        .as_str()
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
}

/// The session holding the token whose hash is `hash`.
async fn lookup(state: &SharedState, hash: &str) -> anyhow::Result<Option<SessionRow>> {
    let hash = hash.to_owned();

    state
        .read(move |reader| sessions::find_by_token(reader, &hash))
        .await
}

/// Request and reply lines until the client closes.
async fn requests(
    reader: &mut (impl AsyncBufRead + Unpin),
    writer: &mut OwnedWriteHalf,
    state: &SharedState,
    hash: &str,
) {
    loop {
        // A line over the limit has no usable id: the connection just closes.
        let Ok(Line::Text(bytes)) = read_line(reader).await else {
            return;
        };

        let session = match lookup(state, hash).await {
            Ok(Some(session)) => session,
            Ok(None) => {
                // On the request wire, so the bridge reports the reason, not a lost connection.
                let id = serde_json::from_slice::<Value>(&bytes)
                    .map_or(Value::Null, |v| v["id"].clone());
                let text = "forbidden: the token is no longer valid";

                let _ = reply(writer, &tool_reply(&id, false, text)).await;

                return;
            }
            Err(error) => {
                tracing::error!(%error, "cannot look up an MCP token");

                return;
            }
        };

        let answer = answer(state, &session, &bytes).await;

        if reply(writer, &answer).await.is_err() {
            return;
        }
    }
}

async fn answer(state: &SharedState, session: &SessionRow, bytes: &[u8]) -> Value {
    let Ok(request) = serde_json::from_slice::<Value>(bytes) else {
        return tool_reply(&Value::Null, false, "the request is not JSON");
    };

    let id = &request["id"];
    let Some(tool) = request["tool"].as_str() else {
        return tool_reply(id, false, "the request has no tool");
    };

    match tools::dispatch(state, session, tool, request["args"].clone()).await {
        Ok(text) => tool_reply(id, true, &text),
        Err(text) => tool_reply(id, false, &text),
    }
}

async fn refuse(writer: &mut OwnedWriteHalf, code: &str, message: &str) {
    let _ = reply(
        writer,
        &json!({"ok": false, "error": code, "message": message}),
    )
    .await;
}

async fn reply(writer: &mut OwnedWriteHalf, message: &Value) -> io::Result<()> {
    let line = format!("{message}\n");

    match tokio::time::timeout(WRITE_LIMIT, writer.write_all(line.as_bytes())).await {
        Ok(written) => written,
        Err(_) => Err(io::ErrorKind::TimedOut.into()),
    }
}

/// Reads one line of at most [`LINE_MAX`] bytes (the newline not included).
async fn read_line(reader: &mut (impl AsyncBufRead + Unpin)) -> io::Result<Line> {
    let mut line = Vec::new();

    loop {
        let chunk = reader.fill_buf().await?;

        if chunk.is_empty() {
            return Ok(if line.is_empty() {
                Line::Eof
            } else {
                Line::Text(line)
            });
        }

        let end = chunk.iter().position(|byte| *byte == b'\n');
        let take = end.map_or(chunk.len(), |at| at + 1);

        if line.len() + take > LINE_MAX + 1 {
            return Ok(Line::TooLong);
        }

        line.extend_from_slice(&chunk[..end.unwrap_or(chunk.len())]);
        reader.consume(take);

        if end.is_some() {
            return Ok(Line::Text(line));
        }
    }
}
