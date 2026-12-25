//! A fake `claude` on the adapter's search path that replays stream-json fixtures and records
//! what the adapter starts it with and writes to it.

use dune_adapters::AdapterKind;
use serde_json::Value;

pub use crate::support::engine::Bench;
pub use crate::support::{find, texts, updates};

impl Bench {
    /// `replays` pairs a role of the fake (`prompt-1`, `steer`, `interrupt`, `answered`) with
    /// the fixture it replays; `meta` is the session's `_meta.dune`.
    pub fn open(replays: &[(&str, &str)], meta: &Value) -> Self {
        Self::launch(AdapterKind::Claude, replays, meta)
    }

    /// The first `want` lines the adapter wrote to the fake's stdin.
    pub fn stdin_lines(&self, want: usize) -> Vec<Value> {
        self.recorded("stdin", want)
    }
}
