//! Drives `serve` over in-memory pipes.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

pub mod engine;

use std::io::{BufRead, BufReader, PipeWriter, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dune_adapters::{AdapterError, AdapterKind, ServeOptions};
use serde_json::{Value, json};

const LIMIT: Duration = Duration::from_secs(20);

pub struct Agent {
    input: Option<PipeWriter>,
    lines: Receiver<String>,
    thread: JoinHandle<Result<(), AdapterError>>,
    next_id: u64,
}

pub fn start() -> Agent {
    start_with(AdapterKind::Fake, ServeOptions::default())
}

pub fn start_with(kind: AdapterKind, options: ServeOptions) -> Agent {
    let (input_read, input) = std::io::pipe().unwrap();
    let (output_read, output) = std::io::pipe().unwrap();
    let (sender, lines) = channel();
    let thread = std::thread::spawn(move || {
        dune_adapters::serve_with(kind, options, BufReader::new(input_read), output)
    });

    std::thread::spawn(move || {
        for line in BufReader::new(output_read).lines() {
            let Ok(line) = line else { break };

            if sender.send(line).is_err() {
                break;
            }
        }
    });

    Agent {
        input: Some(input),
        lines,
        thread,
        next_id: 1,
    }
}

impl Agent {
    pub fn send(&mut self, message: &Value) {
        let input = self.input.as_mut().unwrap();

        writeln!(input, "{message}").unwrap();
    }

    /// Writes bytes as they are, with no framing.
    pub fn send_bytes(&mut self, bytes: &[u8]) {
        let input = self.input.as_mut().unwrap();

        input.write_all(bytes).unwrap();
    }

    /// Sends a request and returns its id.
    pub fn request(&mut self, method: &str, params: Value) -> u64 {
        let id = self.next_id;

        self.next_id += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));

        id
    }

    pub fn notify(&mut self, method: &str, params: Value) {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    /// The next line the agent wrote.
    pub fn next(&mut self) -> Value {
        let line = self.lines.recv_timeout(LIMIT).expect("agent went quiet");

        serde_json::from_str(&line).unwrap()
    }

    pub fn next_raw(&mut self) -> String {
        self.lines.recv_timeout(LIMIT).expect("agent went quiet")
    }

    /// Everything until the response to `id`: the other messages, then the response.
    pub fn until_response(&mut self, id: u64) -> (Vec<Value>, Value) {
        let mut seen = Vec::new();

        loop {
            let message = self.next();

            if message["id"] == id && message.get("method").is_none() {
                return (seen, message);
            }

            seen.push(message);
        }
    }

    /// The next `session/update` update.
    pub fn next_update(&mut self) -> Value {
        let message = self.next();

        assert_eq!(message["method"], "session/update", "{message}");

        message["params"]["update"].clone()
    }

    pub fn initialize(&mut self) -> Value {
        let id = self.request("initialize", json!({"protocolVersion": 1}));

        self.until_response(id).1
    }

    /// `initialize` and `session/new`; returns the session id.
    pub fn open(&mut self, meta: &Value) -> String {
        let (_, reply) = self.open_all(meta);

        reply["result"]["sessionId"].as_str().unwrap().to_owned()
    }

    /// `initialize` and `session/new`: what came before the `session/new` reply, then it.
    pub fn open_all(&mut self, meta: &Value) -> (Vec<Value>, Value) {
        self.open_in("/work", meta)
    }

    /// `open_all` with the session folder `cwd`.
    pub fn open_in(&mut self, cwd: &str, meta: &Value) -> (Vec<Value>, Value) {
        self.open_servers(cwd, meta, &Value::Null)
    }

    /// `open_in` with the ACP `mcpServers` (none when `servers` is null).
    pub fn open_servers(
        &mut self,
        cwd: &str,
        meta: &Value,
        servers: &Value,
    ) -> (Vec<Value>, Value) {
        self.initialize();

        let mut params = json!({"cwd": cwd, "_meta": {"dune": meta}});

        if !servers.is_null() {
            params["mcpServers"] = servers.clone();
        }

        let id = self.request("session/new", params);

        self.until_response(id)
    }

    pub fn prompt(&mut self, session: &str, text: &str) -> u64 {
        self.request(
            "session/prompt",
            json!({"sessionId": session, "prompt": [{"type": "text", "text": text}]}),
        )
    }

    /// Runs one turn to its end: the updates, then the response.
    pub fn turn(&mut self, session: &str, text: &str) -> (Vec<Value>, Value) {
        let id = self.prompt(session, text);

        self.until_response(id)
    }

    /// Reads updates until one of kind `kind` (included).
    pub fn updates_until(&mut self, kind: &str) -> Vec<Value> {
        let mut seen = Vec::new();

        loop {
            let update = self.next_update();
            let done = update["sessionUpdate"] == kind;

            seen.push(update);

            if done {
                return seen;
            }
        }
    }

    /// Sends `_dune/steer` for the pending user item `index` of `session`; returns the request
    /// id.
    pub fn steer(&mut self, session: &str, index: u64, text: &str) -> u64 {
        let params = json!({
            "sessionId": session,
            "messageIndex": index,
            "prompt": [{"type": "text", "text": text}],
        });

        self.request("_dune/steer", params)
    }

    /// Closes stdin and waits for `serve` to return.
    pub fn finish(mut self) -> Result<(), AdapterError> {
        self.input.take();

        self.thread.join().unwrap()
    }
}

/// The text of the `agent_message_chunk` updates among `messages`.
pub fn chunks(messages: &[Value]) -> Vec<String> {
    messages
        .iter()
        .filter(|message| message["params"]["update"]["sessionUpdate"] == "agent_message_chunk")
        .map(|message| {
            message["params"]["update"]["content"]["text"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

/// Polls `probe` on `dir` until it finds something; fails after the time limit.
pub fn wait_for<T>(dir: &Path, mut probe: impl FnMut(&Path) -> Option<T>) -> T {
    let deadline = Instant::now() + LIMIT;

    loop {
        if let Some(found) = probe(dir) {
            return found;
        }

        assert!(Instant::now() < deadline, "the fake engine never got there");
        std::thread::sleep(Duration::from_millis(20));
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
