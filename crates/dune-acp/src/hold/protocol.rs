// Adapted from moe (crates/moe-acp/src/hold.rs), AGPL-3.0-only.
//! The holder wire format: one JSON object per line.
//!
//! Client to holder: `{"dune_hold":"attach","v":1,"from":N}` first, then raw ACP lines for the
//! agent's stdin, or `{"dune_hold":"kill"}`. Holder to client: `hello`, then
//! `{"seq":N,"line":"..."}` frames and finally `{"exit":"<stderr tail>"}`.
//!
//! The `bytes` of the `_dune/oversized` marker is the raw length when the raw line exceeds the
//! cap, and the UTF-8-converted length when only the converted line exceeds it. The additive
//! `head` is the first 1024 bytes of the dropped line, lossy UTF-8, cut on a char boundary, so a
//! client can recognise what was lost (for example the `id` of a response).

use serde::Deserialize;
use serde_json::json;

use super::HOLD_PROTOCOL;

/// The marker line journaled in place of an agent line over the cap.
pub fn oversized_marker(bytes: usize, head: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "method": "_dune/oversized",
        "params": {"bytes": bytes, "head": head},
    })
    .to_string()
}

pub fn hello_frame(oldest: u64, last: u64) -> String {
    json!({"dune_hold": "hello", "v": HOLD_PROTOCOL, "oldest": oldest, "last": last}).to_string()
}

pub fn line_frame(seq: u64, line: &str) -> String {
    json!({"seq": seq, "line": line}).to_string()
}

pub fn exit_frame(tail: &str) -> String {
    json!({"exit": tail}).to_string()
}

pub fn unsupported_frame(version: u64) -> String {
    json!({
        "dune_hold": "error",
        "message": format!("holder protocol {HOLD_PROTOCOL} cannot serve v{version}"),
    })
    .to_string()
}

/// The first line of a connection. Unknown fields are ignored.
#[derive(Debug, Deserialize)]
#[serde(tag = "dune_hold", rename_all = "snake_case")]
pub enum Greeting {
    Attach {
        /// Required: an attach without it is not one of ours.
        v: u64,
        #[serde(default)]
        from: u64,
    },
}

/// `Some` for an attach; anything else is a liveness probe or noise.
pub fn parse_greeting(line: &str) -> Option<Greeting> {
    serde_json::from_str(line.trim()).ok()
}

/// Whether a client line is the kill command. Checked by prefix first: agent traffic can be
/// megabytes per line and is not parsed.
pub fn is_kill(line: &str) -> bool {
    #[derive(Deserialize)]
    #[serde(tag = "dune_hold", rename_all = "snake_case")]
    enum Command {
        Kill,
    }

    line.starts_with("{\"dune_hold\"") && serde_json::from_str::<Command>(line).is_ok()
}
