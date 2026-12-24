use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

use crate::command::CommandFrame;
use crate::envelope::Envelope;
use crate::handshake::Hello;

/// Failure to decode a frame.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum WireError {
    #[error("invalid JSON: {0}")]
    InvalidJson(String),
    #[error("unknown frame type: {0}")]
    UnknownFrameType(String),
    #[error("bad stream header")]
    BadStreamHeader,
}

/// A text frame sent by a client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(export)]
pub enum ClientFrame {
    #[serde(rename = "hello")]
    Hello(Hello),
    #[serde(rename = "command")]
    Command(CommandFrame),
}

/// Decodes a client text frame.
pub fn decode_client(text: &str) -> Result<ClientFrame, WireError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| WireError::InvalidJson(e.to_string()))?;
    let kind = value
        .get("type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();

    if kind != "hello" && kind != "command" {
        return Err(WireError::UnknownFrameType(kind.to_owned()));
    }

    serde_json::from_value(value).map_err(|e| WireError::InvalidJson(e.to_string()))
}

/// Encodes an envelope as a JSON text frame.
pub fn encode_envelope(env: &Envelope) -> String {
    serde_json::to_string(env).unwrap_or_else(|_| String::from("{}"))
}
