//! A fake engine on the adapter's search path: a script that replays fixtures and records what
//! the adapter starts it with and writes to it.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use dune_adapters::{AdapterKind, ServeOptions};
use serde_json::Value;
use tempfile::TempDir;

use super::{Agent, start_with, updates, wait_for};

pub struct Bench {
    dir: TempDir,
    pub agent: Agent,
    pub session: String,
    /// Every message the adapter wrote while the session opened, its reply last.
    pub opened: Vec<Value>,
}

impl Bench {
    /// Starts adapter `kind` with its fake engine (`tests/fixtures/<engine>/<engine>.sh`) on the
    /// search path and opens a session in the bench's folder with `_meta.dune` `meta`.
    /// `replays` pairs a role of the fake with the fixture it replays.
    pub fn launch(kind: AdapterKind, replays: &[(&str, &str)], meta: &Value) -> Self {
        Self::launch_with(kind, replays, meta, &Value::Null, |_| {})
    }

    /// `launch` with the ACP `mcpServers` of `session/new`, after `before` set up the folder.
    pub fn launch_with(
        kind: AdapterKind,
        replays: &[(&str, &str)],
        meta: &Value,
        servers: &Value,
        before: impl FnOnce(&Path),
    ) -> Self {
        let (dir, mut agent) = prepare(kind, replays);

        before(dir.path());

        let cwd = dir.path().to_str().unwrap().to_owned();
        let (mut opened, reply) = agent.open_servers(&cwd, meta, servers);
        let session = reply["result"]["sessionId"].as_str().unwrap().to_owned();

        opened.push(reply);

        Self {
            dir,
            agent,
            session,
            opened,
        }
    }

    /// The session folder: the folder the fake engine lives in.
    pub fn folder(&self) -> &str {
        self.dir.path().to_str().unwrap()
    }

    /// The arguments the fake was started with.
    pub fn argv(&self) -> Vec<String> {
        let text = wait_for(self.dir.path(), |dir| {
            fs::read_to_string(dir.join("argv")).ok()
        });

        text.lines().map(str::to_owned).collect()
    }

    /// The JSON lines the fake recorded in `file`, once there are `want` of them.
    pub fn recorded(&self, file: &str, want: usize) -> Vec<Value> {
        wait_for(self.dir.path(), |dir| {
            let text = fs::read_to_string(dir.join(file)).ok()?;
            let lines: Vec<Value> = text
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();

            (lines.len() >= want).then_some(lines)
        })
    }

    /// Runs one turn: its updates, then the prompt response.
    pub fn turn(&mut self, text: &str) -> (Vec<Value>, Value) {
        let (messages, reply) = self.agent.turn(&self.session, text);

        (updates(&messages), reply)
    }

    pub fn prompt(&mut self, text: &str) -> u64 {
        self.agent.prompt(&self.session, text)
    }

    /// Prompts, and waits until the turn is visibly running; the prompt's request id.
    pub fn running(&mut self) -> u64 {
        let prompt = self.prompt("start");

        self.updates_until("agent_message_chunk");

        prompt
    }

    /// Reads updates until one of kind `kind` (included).
    pub fn updates_until(&mut self, kind: &str) -> Vec<Value> {
        self.agent.updates_until(kind)
    }

    /// Sends `_dune/steer` for the pending user item `index`; returns the request id.
    pub fn steer(&mut self, index: u64, text: &str) -> u64 {
        self.agent.steer(&self.session, index, text)
    }
}

/// A folder with adapter `kind`'s fake engine and the fixtures `replays` (role, fixture), and
/// the adapter started with that folder as its search path.
pub fn prepare(kind: AdapterKind, replays: &[(&str, &str)]) -> (TempDir, Agent) {
    let engine = kind.as_str();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(engine);

    let dir = tempfile::tempdir().unwrap();
    let fake = dir.path().join(engine);

    fs::copy(fixtures.join(format!("{engine}.sh")), &fake).unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();

    for (role, fixture) in replays {
        let from: PathBuf = fixtures.join(format!("{fixture}.jsonl"));

        fs::copy(from, dir.path().join(format!("{role}.jsonl"))).unwrap();
    }

    let options = ServeOptions {
        search_path: Some(dir.path().as_os_str().to_owned()),
        ..ServeOptions::default()
    };

    (dir, start_with(kind, options))
}

/// `session/new` in a folder that does not exist is refused, and no engine is started.
pub fn a_missing_folder_is_refused(kind: AdapterKind) {
    let (dir, mut agent) = prepare(kind, &[]);
    let missing = dir.path().join("gone");
    let (_, reply) = agent.open_in(missing.to_str().unwrap(), &serde_json::json!({}));

    assert_eq!(
        reply["error"]["message"],
        format!("the session folder {} does not exist", missing.display())
    );
    assert!(!dir.path().join("argv").exists(), "no engine was started");
}
