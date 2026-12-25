// Adapted from moe (crates/moe-adapters/src/lib.rs), AGPL-3.0-only.
//! An engine's stdout, read one JSON line at a time on a thread of its own.

use std::io::{BufReader, Read};
use std::sync::{Arc, Weak};

use dune_acp::hold::LINE_CAP_BYTES;
use dune_acp::hold::lines::{Item, Overflow, read_capped};
use serde_json::Value;

/// Reads `stdout` on the thread `name` and hands each line to `on_line` with its `owner`, until
/// it closes or the owner is gone, then runs `on_end`. Lines that are not JSON are skipped, and
/// so are lines over [`LINE_CAP_BYTES`], which are never buffered whole.
pub(crate) fn read_lines<T: Send + Sync + 'static>(
    stdout: impl Read + Send + 'static,
    name: &str,
    owner: Weak<T>,
    on_line: impl FnMut(&Arc<T>, &Value) + Send + 'static,
    on_end: impl FnOnce() + Send + 'static,
) -> std::io::Result<()> {
    read_capped_lines(stdout, name, owner, on_line, on_end, LINE_CAP_BYTES)
}

/// [`read_lines`] with a line cap of `cap` bytes.
fn read_capped_lines<T: Send + Sync + 'static>(
    stdout: impl Read + Send + 'static,
    name: &str,
    owner: Weak<T>,
    mut on_line: impl FnMut(&Arc<T>, &Value) + Send + 'static,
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
                    Ok(message) => on_line(&me, &message),
                    Err(_) => tracing::debug!("non-JSON line from the engine"),
                },
                Item::Oversized { bytes, .. } => {
                    tracing::warn!(bytes, "an engine line over the cap was skipped");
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
    fn an_oversized_line_is_skipped_and_the_next_one_still_arrives() {
        let big = format!("{{\"big\":\"{}\"}}\n", "x".repeat(64));
        let input = format!("{big}{{\"ok\":1}}\n").into_bytes();
        let owner = Arc::new(Mutex::new(Vec::new()));
        let (done, ended) = mpsc::channel();

        read_capped_lines(
            std::io::Cursor::new(input),
            "test-read",
            Arc::downgrade(&owner),
            |seen: &Arc<Mutex<Vec<Value>>>, line| seen.lock().unwrap().push(line.clone()),
            move || done.send(()).unwrap(),
            32,
        )
        .unwrap();

        ended.recv().unwrap();

        assert_eq!(*owner.lock().unwrap(), [serde_json::json!({"ok": 1})]);
    }
}
