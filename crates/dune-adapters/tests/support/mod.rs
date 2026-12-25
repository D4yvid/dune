//! Drives `serve` over in-memory pipes.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader, PipeWriter, Write};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::Duration;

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
        self.initialize();

        let id = self.request(
            "session/new",
            json!({"cwd": "/work", "_meta": {"dune": meta}}),
        );

        let (_, reply) = self.until_response(id);

        reply["result"]["sessionId"].as_str().unwrap().to_owned()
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
