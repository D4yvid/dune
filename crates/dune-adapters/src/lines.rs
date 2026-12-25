// Adapted from moe (crates/moe-adapters/src/lib.rs), AGPL-3.0-only.
//! An engine's stdout, read one JSON line at a time on a thread of its own.

use std::io::{BufRead, BufReader, Read};
use std::sync::{Arc, Weak};

use serde_json::Value;

/// Reads `stdout` on the thread `name` and hands each line to `on_line` with its `owner`, until
/// it closes or the owner is gone, then runs `on_end`. Lines that are not JSON are skipped.
pub(crate) fn read_lines<T: Send + Sync + 'static>(
    stdout: impl Read + Send + 'static,
    name: &str,
    owner: Weak<T>,
    mut on_line: impl FnMut(&Arc<T>, &Value) + Send + 'static,
    on_end: impl FnOnce() + Send + 'static,
) -> std::io::Result<()> {
    let reader = move || {
        let mut input = BufReader::new(stdout);
        let mut raw = Vec::new();

        loop {
            raw.clear();

            if !matches!(input.read_until(b'\n', &mut raw), Ok(read) if read > 0) {
                break;
            }

            let Some(me) = owner.upgrade() else {
                break;
            };

            match serde_json::from_slice::<Value>(&raw) {
                Ok(message) => on_line(&me, &message),
                Err(_) => tracing::debug!("non-JSON line from the engine"),
            }
        }

        on_end();
    };

    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(reader)
        .map(drop)
}
