//! A fake `codex` on the adapter's search path that answers app-server JSON-RPC from fixtures
//! and records what the adapter starts it with and sends it.

use dune_adapters::AdapterKind;
use serde_json::Value;

pub use crate::support::engine::Bench;
pub use crate::support::{find, texts, updates};

/// The fixtures every start answers from, by the fake's role names.
const SETUP: [(&str, &str); 4] = [
    ("initialize", "initialize"),
    ("thread-start", "thread_start"),
    ("thread-resume", "thread_resume"),
    ("model-list", "model_list"),
];

impl Bench {
    /// `replays` pairs a role of the fake (`turn-start-1`, `turn-steer`, `turn-interrupt`,
    /// `answered`) with the fixture it answers from; `meta` is the session's `_meta.dune`.
    /// `opened` ends with the `session/new` reply, then the resume token announced after it.
    pub fn open(replays: &[(&str, &str)], meta: &Value) -> Self {
        Self::open_with(replays, meta, &Value::Null)
    }

    /// `open` with the ACP `mcpServers` of `session/new`.
    pub fn open_with(replays: &[(&str, &str)], meta: &Value, servers: &Value) -> Self {
        let roles: Vec<(&str, &str)> = SETUP.iter().chain(replays).copied().collect();
        let mut bench = Self::launch_with(AdapterKind::Codex, &roles, meta, servers, |_| {});
        let token = bench.agent.next_update();

        bench.opened.push(token);

        bench
    }

    /// The first `want` lines the adapter wrote to the fake.
    pub fn sent(&self, want: usize) -> Vec<Value> {
        self.recorded("requests", want)
    }

    /// The first line the adapter sent with method `method`, once it was sent.
    pub fn sent_method(&self, method: &str) -> Value {
        let mut want = 1;

        loop {
            let sent = self.sent(want);

            if let Some(line) = sent.iter().find(|line| line["method"] == method) {
                return line.clone();
            }

            want = sent.len() + 1;
        }
    }
}
