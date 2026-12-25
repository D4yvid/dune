// Adapted from moe (crates/moe-adapters/src/lib.rs), AGPL-3.0-only.
//! An engine's stdout, read one JSON line at a time on a thread of its own.

use std::io::{BufReader, Read};
use std::sync::{Arc, Weak};

use dune_acp::hold::LINE_CAP_BYTES;
use dune_acp::hold::lines::{Item, Overflow, read_capped};
use serde_json::{Value, json};

/// What the reader hands on: an engine message, or the size of a line over the cap.
pub(crate) enum Incoming<'a> {
    Message(&'a Value),
    Oversized(usize),
}

/// The update that tells the owner an engine line of `bytes` bytes was skipped: agent text, so
/// it shows in the turn it hit.
pub(crate) fn oversized_notice(bytes: usize) -> Value {
    let text =
        format!("\n\n**dune:** an engine message of {bytes} bytes was too large and was skipped\n");

    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}})
}

/// Reads `stdout` on the thread `name` and hands each line to `on_line` with its `owner`, until
/// it closes or the owner is gone, then runs `on_end`. Lines that are not JSON are skipped; a
/// line over [`LINE_CAP_BYTES`] is never buffered whole and reaches `on_line` as its size.
pub(crate) fn read_lines<T: Send + Sync + 'static>(
    stdout: impl Read + Send + 'static,
    name: &str,
    owner: Weak<T>,
    on_line: impl FnMut(&Arc<T>, Incoming<'_>) + Send + 'static,
    on_end: impl FnOnce() + Send + 'static,
) -> std::io::Result<()> {
    read_capped_lines(stdout, name, owner, on_line, on_end, LINE_CAP_BYTES)
}

/// [`read_lines`] with a line cap of `cap` bytes.
fn read_capped_lines<T: Send + Sync + 'static>(
    stdout: impl Read + Send + 'static,
    name: &str,
    owner: Weak<T>,
    mut on_line: impl FnMut(&Arc<T>, Incoming<'_>) + Send + 'static,
    on_end: impl FnOnce() + Send + 'static,
    cap: usize,
) -> std::io::Result<()> {
    let reader = move || {
        let mut input = BufReader::new(stdout);

        while let Ok(Some(item)) = read_capped(&mut input, cap, Overflow::Drain) {
            let Some(me) = owner.upgrade() else {
                break;
            };

            match item {
                Item::Line(line) => match serde_json::from_str::<Value>(&line) {
                    Ok(message) => on_line(&me, Incoming::Message(&message)),
                    Err(_) => tracing::debug!("non-JSON line from the engine"),
                },
                Item::Oversized { bytes, .. } => {
                    tracing::warn!(bytes, "an engine line over the cap was skipped");
                    on_line(&me, Incoming::Oversized(bytes));
                }
            }
        }

        on_end();
    };

    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(reader)
        .map(drop)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn an_oversized_line_is_reported_and_the_next_one_still_arrives() {
        let big = format!("{{\"big\":\"{}\"}}\n", "x".repeat(64));
        let input = format!("{big}{{\"ok\":1}}\n").into_bytes();
        let owner = Arc::new(Mutex::new(Vec::new()));
        let (done, ended) = mpsc::channel();
        let on_line = |seen: &Arc<Mutex<Vec<Value>>>, incoming: Incoming<'_>| {
            let value = match incoming {
                Incoming::Message(message) => message.clone(),
                Incoming::Oversized(bytes) => json!({"oversized": bytes}),
            };

            seen.lock().unwrap().push(value);
        };

        read_capped_lines(
            std::io::Cursor::new(input),
            "test-read",
            Arc::downgrade(&owner),
            on_line,
            move || done.send(()).unwrap(),
            32,
        )
        .unwrap();

        ended.recv().unwrap();

        assert_eq!(
            *owner.lock().unwrap(),
            [json!({"oversized": 74}), json!({"ok": 1})]
        );
    }

    #[test]
    fn the_oversized_notice_is_agent_text() {
        assert_eq!(
            oversized_notice(9_000_000),
            json!({
                "sessionUpdate": "agent_message_chunk",
                "content": {
                    "type": "text",
                    "text": "\n\n**dune:** an engine message of 9000000 bytes was too large and was skipped\n"
                }
            })
        );
    }
}
