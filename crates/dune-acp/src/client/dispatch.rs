// Adapted from moe (crates/moe-acp/src/lib.rs), AGPL-3.0-only.
//! The reader task: holder frames in, events and resolved requests out.

use std::io;
use std::sync::Weak;

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::net::unix::OwnedReadHalf;
use tokio::sync::mpsc::UnboundedSender;

use super::rpc::{Closed, Inner};
use super::scan::top_level_id;
use super::{AcpError, AcpEvent, HoldHello};
use crate::hold::HOLD_PROTOCOL;

type Events = UnboundedSender<AcpEvent>;
type Reader = BufReader<OwnedReadHalf>;

/// The longest holder frame read: an 8 MiB agent line, JSON-escaped (worst case six times the
/// size), fits. A longer one is a broken peer and ends the connection instead of growing memory.
const FRAME_CAP: u64 = 64 << 20;

#[derive(Deserialize)]
struct Frame {
    seq: Option<u64>,
    line: Option<String>,
    exit: Option<String>,
    dune_hold: Option<String>,
    message: Option<String>,
}

async fn read_frame(reader: &mut Reader) -> Result<Option<String>, AcpError> {
    let mut buf = Vec::new();
    let read = reader.take(FRAME_CAP).read_until(b'\n', &mut buf).await?;

    if read == 0 {
        return Ok(None);
    }

    if buf.last() != Some(&b'\n') && u64::try_from(read).is_ok_and(|read| read >= FRAME_CAP) {
        return Err(AcpError::Protocol("holder frame too large".to_owned()));
    }

    Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
}

/// The first frame: the hello, or the holder's refusal.
pub(super) async fn read_hello(reader: &mut Reader) -> Result<HoldHello, AcpError> {
    let line = read_frame(reader)
        .await?
        .ok_or_else(|| AcpError::Socket(io::ErrorKind::UnexpectedEof.into()))?;

    let frame: Frame = serde_json::from_str(&line)
        .map_err(|error| AcpError::Protocol(format!("holder sent a bad hello: {error}")))?;

    match frame.dune_hold.as_deref() {
        Some("hello") => {
            let hello: HoldHello = serde_json::from_str(&line)
                .map_err(|error| AcpError::Protocol(format!("holder sent a bad hello: {error}")))?;

            if hello.v == HOLD_PROTOCOL {
                Ok(hello)
            } else {
                Err(AcpError::HolderVersion(hello.v))
            }
        }
        Some("error") => Err(AcpError::Protocol(
            frame.message.unwrap_or_else(|| "holder refused".to_owned()),
        )),
        _ => Err(AcpError::Protocol(
            "the holder did not start with a hello".to_owned(),
        )),
    }
}

/// Reads frames until the exit frame or the end of the connection, then reports which it was.
pub(super) async fn pump(weak: Weak<Inner>, events: Events, mut reader: Reader) {
    let ended = read_until_exit(&weak, &events, &mut reader).await;

    let (closed, event) = match ended {
        Ended::Exit(tail) => {
            tracing::debug!(stderr_tail = %tail.lines().last().unwrap_or_default(), "agent exited");

            (Closed::Exited, Some(AcpEvent::Exited(tail)))
        }
        Ended::Lost(reason) => {
            tracing::warn!(%reason, "holder connection lost");

            (Closed::Disconnected(reason), Some(AcpEvent::Disconnected))
        }
        Ended::Listenerless => (
            Closed::Disconnected("event receiver dropped".to_owned()),
            None,
        ),
    };

    if let Some(inner) = weak.upgrade() {
        inner.fail(&closed);
    }

    if let Some(event) = event {
        let _ = events.send(event);
    }
}

enum Ended {
    Exit(String),
    Lost(String),
    Listenerless,
}

async fn read_until_exit(weak: &Weak<Inner>, events: &Events, reader: &mut Reader) -> Ended {
    loop {
        let line = match read_frame(reader).await {
            Ok(Some(line)) => line,
            Ok(None) => return Ended::Lost("holder connection closed".to_owned()),
            Err(error) => return Ended::Lost(error.to_string()),
        };

        let Ok(frame) = serde_json::from_str::<Frame>(&line) else {
            continue;
        };

        if let Some(tail) = frame.exit {
            return Ended::Exit(tail);
        }

        let Some(inner) = weak.upgrade() else {
            return Ended::Listenerless;
        };

        if !handle_frame(&inner, events, frame.seq, frame.line) {
            return Ended::Listenerless;
        }
    }
}

/// One journaled line: its events, then its seq. False when nobody listens anymore.
fn handle_frame(inner: &Inner, events: &Events, seq: Option<u64>, line: Option<String>) -> bool {
    let open = match line
        .as_deref()
        .map(|line| serde_json::from_str::<Value>(line.trim()))
    {
        Some(Ok(message)) => dispatch(inner, events, message),
        _ => {
            tracing::debug!("non-JSON line from the agent");

            true
        }
    };

    match seq {
        Some(seq) => {
            inner.seq.store(seq, std::sync::atomic::Ordering::Relaxed);

            events.send(AcpEvent::Seq(seq)).is_ok() && open
        }
        None => open,
    }
}

/// Routes one message from the agent. False when nobody listens anymore.
fn dispatch(inner: &Inner, events: &Events, message: Value) -> bool {
    let method = message.get("method").and_then(Value::as_str);
    let id = message.get("id").filter(|id| !id.is_null());

    match (method, id) {
        (Some("session/update"), None) => events
            .send(AcpEvent::Update(message["params"].clone()))
            .is_ok(),
        (Some("session/request_permission"), Some(id)) => events
            .send(AcpEvent::Permission {
                id: id.clone(),
                params: message["params"].clone(),
            })
            .is_ok(),
        // We advertise no fs or terminal capability, so any other request is unexpected.
        (Some(method), Some(id)) => {
            tracing::warn!(method, "agent made a request dune does not handle");
            inner.send(&json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32601, "message": format!("dune does not handle {method}")},
            }));

            true
        }
        (Some("_dune/oversized"), None) => oversized(inner, events, &message["params"]),
        (None, Some(_)) => respond_to_request(inner, events, message),
        _ => true,
    }
}

/// A line the holder dropped: tell the consumer, and fail the request it answered, if any.
fn oversized(inner: &Inner, events: &Events, params: &Value) -> bool {
    let bytes = params["bytes"].as_u64().unwrap_or(0);

    tracing::warn!(bytes, "agent line over the holder cap");

    if let Some(id) = params["head"].as_str().and_then(top_level_id) {
        let message = format!("agent response too large ({bytes} bytes)");

        inner.resolve(id, Err(AcpError::Protocol(message)));
    }

    events.send(AcpEvent::Oversized { bytes }).is_ok()
}

fn respond_to_request(inner: &Inner, events: &Events, message: Value) -> bool {
    let id = message["id"].as_u64();
    let result = match message.get("error") {
        Some(error) => Err(AcpError::Rpc {
            code: error["code"].as_i64().unwrap_or(0),
            message: error_text(error),
        }),
        None => Ok(message.get("result").cloned().unwrap_or(Value::Null)),
    };

    if id.is_some_and(|id| inner.resolve(id, result)) {
        return true;
    }

    events.send(AcpEvent::Orphan(message)).is_ok()
}

fn error_text(error: &Value) -> String {
    let message = error["message"].as_str().unwrap_or("error");

    match error.get("data") {
        Some(Value::String(data)) => format!("{message}: {data}"),
        Some(data) if !data.is_null() => format!("{message}: {data}"),
        _ => message.to_owned(),
    }
}
