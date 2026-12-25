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
    /// A `command` frame whose fields do not match its kind; carries the
    /// frame's `id` when it had a string one, so the error can echo it.
    #[error("bad command: {message}")]
    BadCommand { id: Option<String>, message: String },
    #[error("unknown frame type: {0}")]
    UnknownFrameType(String),
    /// The frame has no string `type` field.
    #[error("frame has no string type field")]
    MissingType,
    #[error("bad stream header")]
    BadStreamHeader,
    #[error("encode failed: {0}")]
    Encode(String),
}

impl WireError {
    /// The `id` of the command frame that failed to decode, if known.
    #[must_use]
    pub fn command_id(&self) -> Option<&str> {
        match self {
            WireError::BadCommand { id, .. } => id.as_deref(),
            _ => None,
        }
    }
}

/// A text frame sent by a client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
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
        .ok_or(WireError::MissingType)?
        .to_owned();

    if kind != "hello" && kind != "command" {
        return Err(WireError::UnknownFrameType(kind));
    }

    let id = (kind == "command")
        .then(|| value.get("id").and_then(serde_json::Value::as_str))
        .flatten()
        .map(str::to_owned);

    serde_json::from_value(value).map_err(|e| match kind.as_str() {
        "command" => WireError::BadCommand {
            id,
            message: e.to_string(),
        },
        _ => WireError::InvalidJson(e.to_string()),
    })
}

/// Encodes an envelope as a JSON text frame.
///
/// Every `Envelope` serializes today (string keys only, finite numbers become
/// `null`), so [`WireError::Encode`] is not expected; it is reported rather
/// than hidden so a future non-serializable event fails visibly.
pub fn try_encode_envelope(env: &Envelope) -> Result<String, WireError> {
    encode(env)
}

fn encode<T: Serialize>(value: &T) -> Result<String, WireError> {
    serde_json::to_string(value).map_err(|e| WireError::Encode(e.to_string()))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_value_that_cannot_serialize_is_an_encode_error() {
        // JSON object keys must be strings; a map keyed by a pair is not.
        let value = BTreeMap::from([((1, 2), 3)]);

        assert!(matches!(encode(&value), Err(WireError::Encode(_))));
    }
}
