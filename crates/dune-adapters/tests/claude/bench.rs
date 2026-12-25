//! A fake `claude` on the adapter's search path that replays stream-json fixtures and records
//! what the adapter starts it with and writes to it.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use dune_adapters::{AdapterKind, ServeOptions};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::support::{Agent, start_with};

const LIMIT: Duration = Duration::from_secs(20);

pub struct Bench {
    dir: TempDir,
    pub agent: Agent,
    pub session: String,
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/claude")
}

impl Bench {
    /// `replays` pairs a role of the fake (`prompt-1`, `steer`, `interrupt`, `answered`) with
    /// the fixture it replays; `meta` is the session's `_meta.dune`.
    pub fn open(replays: &[(&str, &str)], meta: &Value) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let claude = dir.path().join("claude");

        fs::copy(fixtures().join("claude.sh"), &claude).unwrap();
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();

        for (role, fixture) in replays {
            let from = fixtures().join(format!("{fixture}.jsonl"));

            fs::copy(from, dir.path().join(format!("{role}.jsonl"))).unwrap();
        }

        let options = ServeOptions {
            search_path: Some(dir.path().as_os_str().to_owned()),
            ..ServeOptions::default()
        };

        let mut agent = start_with(AdapterKind::Claude, options);
        let session = agent.open(meta);

        Self {
            dir,
            agent,
            session,
        }
    }

    /// The arguments the fake was started with.
    pub fn argv(&self) -> Vec<String> {
        let text = self.wait_for(|dir| fs::read_to_string(dir.join("argv")).ok());

        text.lines().map(str::to_owned).collect()
    }

    /// The first `want` lines the adapter wrote to the fake's stdin.
    pub fn stdin_lines(&self, want: usize) -> Vec<Value> {
        self.wait_for(|dir| {
            let text = fs::read_to_string(dir.join("stdin")).ok()?;
            let lines: Vec<Value> = text
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();

            (lines.len() >= want).then_some(lines)
        })
    }

    fn wait_for<T>(&self, mut probe: impl FnMut(&Path) -> Option<T>) -> T {
        let deadline = Instant::now() + LIMIT;

        loop {
            if let Some(found) = probe(self.dir.path()) {
                return found;
            }

            assert!(Instant::now() < deadline, "the fake claude never got there");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Runs one turn: its updates, then the prompt response.
    pub fn turn(&mut self, text: &str) -> (Vec<Value>, Value) {
        let (messages, reply) = self.agent.turn(&self.session, text);

        (updates(&messages), reply)
    }

    pub fn prompt(&mut self, text: &str) -> u64 {
        self.agent.prompt(&self.session, text)
    }

    /// Reads updates until one of kind `kind` (included).
    pub fn updates_until(&mut self, kind: &str) -> Vec<Value> {
        let mut seen = Vec::new();

        loop {
            let update = self.agent.next_update();
            let done = update["sessionUpdate"] == kind;

            seen.push(update);

            if done {
                return seen;
            }
        }
    }

    /// Sends `_dune/steer` for the pending user item `index`; returns the request id.
    pub fn steer(&mut self, index: u64, text: &str) -> u64 {
        let params = json!({
            "sessionId": self.session,
            "messageIndex": index,
            "prompt": [{"type": "text", "text": text}],
        });

        self.agent.request("_dune/steer", params)
    }
}

/// The `session/update` updates among `messages`.
pub fn updates(messages: &[Value]) -> Vec<Value> {
    messages
        .iter()
        .filter(|message| message["method"] == "session/update")
        .map(|message| message["params"]["update"].clone())
        .collect()
}

/// The text of the updates of kind `kind`.
pub fn texts(updates: &[Value], kind: &str) -> Vec<String> {
    updates
        .iter()
        .filter(|update| update["sessionUpdate"] == kind)
        .map(|update| update["content"]["text"].as_str().unwrap().to_owned())
        .collect()
}

/// The first update of kind `kind`.
pub fn find<'a>(updates: &'a [Value], kind: &str) -> &'a Value {
    updates
        .iter()
        .find(|update| update["sessionUpdate"] == kind)
        .unwrap_or_else(|| panic!("no {kind} among {updates:?}"))
}
