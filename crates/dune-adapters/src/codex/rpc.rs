// Adapted from moe (crates/moe-adapters/src/codex.rs), AGPL-3.0-only.
//! JSON-RPC to `codex app-server` over its stdin, and the requests waiting for its answer.
//!
//! `stdin` and `pending` are leaves: neither is held while the other is taken, nor while a
//! reply runs. Once the app-server's stdout closed, `close` fails every waiting request and any
//! later request fails at once, so no reply is ever left waiting.

use std::collections::HashMap;
use std::io::Write;
use std::process::ChildStdin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use serde_json::{Value, json};

use crate::{AdapterError, Done, locked};

/// How long a setup request may wait for its answer.
pub(super) const CALL_LIMIT: Duration = Duration::from_secs(60);

/// What every request gets once the app-server is gone.
pub(super) const EXITED: &str = "codex exited";

#[derive(Default)]
struct Pending {
    replies: HashMap<u64, Done>,
    /// The method each waiting request asked.
    methods: HashMap<u64, String>,
    /// The app-server's stdout closed: nothing will be answered any more.
    closed: bool,
}

pub(super) struct Rpc {
    stdin: Mutex<ChildStdin>,
    next: AtomicU64,
    pending: Mutex<Pending>,
    /// A write failed: the app-server no longer reads its stdin.
    broken: AtomicBool,
}

impl Rpc {
    pub(super) fn new(stdin: ChildStdin) -> Self {
        Self {
            stdin: Mutex::new(stdin),
            next: AtomicU64::new(1),
            pending: Mutex::new(Pending::default()),
            broken: AtomicBool::new(false),
        }
    }

    fn write(&self, message: &Value) -> std::io::Result<()> {
        let mut stdin = locked(&self.stdin);
        let written = writeln!(stdin, "{message}").and_then(|()| stdin.flush());

        if written.is_err() {
            self.broken.store(true, Ordering::SeqCst);
        }

        written
    }

    /// Whether the app-server is going away: a write to it failed, or its stdout closed.
    pub(super) fn gone(&self) -> bool {
        self.broken.load(Ordering::SeqCst) || locked(&self.pending).closed
    }

    /// Sends a message nobody answers; a failed write is only logged (the reader sees the exit).
    fn send(&self, message: &Value) {
        if let Err(error) = self.write(message) {
            tracing::warn!(%error, "write to codex failed");
        }
    }

    /// Sends `method`; `reply` gets its result or error message, `codex exited` when it never
    /// comes. It runs on the reader thread, or here when the request cannot be sent.
    pub(super) fn request(&self, method: &str, params: Value, reply: Done) {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let refused = {
            let mut pending = locked(&self.pending);

            if pending.closed {
                Some(reply)
            } else {
                pending.replies.insert(id, reply);
                pending.methods.insert(id, method.to_owned());

                None
            }
        };

        if let Some(reply) = refused {
            reply(Err(EXITED.to_owned()));

            return;
        }

        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});

        if let Err(error) = self.write(&message) {
            // Nothing will ever answer: fail the request now instead of leaving it waiting.
            tracing::warn!(%error, method, "write to codex failed");

            // Bound first: the guard must drop before the reply runs.
            let reply = {
                let mut pending = locked(&self.pending);

                pending.methods.remove(&id);
                pending.replies.remove(&id)
            };

            if let Some(reply) = reply {
                reply(Err(error.to_string()));
            }
        }
    }

    /// A blocking request, for the setup on the adapter's own thread, waiting at most `limit`.
    pub(super) fn call(
        &self,
        method: &str,
        params: Value,
        limit: Duration,
    ) -> Result<Value, AdapterError> {
        let (sender, answer) = mpsc::channel();

        self.request(
            method,
            params,
            Box::new(move |result| drop(sender.send(result))),
        );

        let failed = |reason: String| AdapterError::Backend(format!("codex {method}: {reason}"));

        answer
            .recv_timeout(limit)
            .map_err(|_| failed("no answer".to_owned()))?
            .map_err(failed)
    }

    pub(super) fn notify(&self, method: &str) {
        self.send(&json!({"jsonrpc": "2.0", "method": method}));
    }

    /// Answers the app-server's request `id`.
    pub(super) fn respond(&self, id: &Value, result: Value) {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }

    pub(super) fn respond_error(&self, id: &Value, code: i64, message: &str) {
        self.send(
            &json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}),
        );
    }

    /// The method of the waiting request `id`, `None` once it is answered.
    pub(super) fn method_of(&self, id: &Value) -> Option<String> {
        locked(&self.pending).methods.get(&id.as_u64()?).cloned()
    }

    /// Hands the app-server's answer to one of our requests to whoever asked.
    pub(super) fn resolve(&self, message: &Value) {
        let reply = message["id"].as_u64().and_then(|id| {
            let mut pending = locked(&self.pending);

            pending.methods.remove(&id);
            pending.replies.remove(&id)
        });

        let Some(reply) = reply else {
            return;
        };

        match message.get("error") {
            Some(error) => reply(Err(error["message"]
                .as_str()
                .unwrap_or("codex error")
                .to_owned())),
            None => reply(Ok(message["result"].clone())),
        }
    }

    /// The app-server is gone: every waiting request fails, after the lock drops.
    pub(super) fn close(&self) {
        let replies: Vec<Done> = {
            let mut pending = locked(&self.pending);

            pending.closed = true;
            pending.methods.clear();
            pending.replies.drain().map(|(_, reply)| reply).collect()
        };

        for reply in replies {
            reply(Err(EXITED.to_owned()));
        }
    }
}

#[cfg(test)]
#[path = "rpc_tests.rs"]
mod tests;
