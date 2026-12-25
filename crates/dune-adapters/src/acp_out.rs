// Adapted from moe (crates/moe-adapters/src/lib.rs), AGPL-3.0-only.
//! The ACP side of an adapter: writes to the client and routes its answers to our requests.

use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::locked;

type Callback = Box<dyn FnOnce(Value) + Send>;

/// JSON-RPC error code of an adapter or backend failure.
const SERVER_ERROR: i64 = -32000;

#[derive(Clone)]
pub struct AcpOut {
    out: Arc<Mutex<Box<dyn Write + Send>>>,
    next: Arc<AtomicU64>,
    waiting: Arc<Mutex<HashMap<u64, Callback>>>,
}

impl AcpOut {
    pub(crate) fn new(out: impl Write + Send + 'static) -> Self {
        Self {
            out: Arc::new(Mutex::new(Box::new(out))),
            next: Arc::new(AtomicU64::new(1)),
            waiting: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn send(&self, message: &Value) {
        let mut out = locked(&self.out);

        if let Err(error) = writeln!(out, "{message}").and_then(|()| out.flush()) {
            tracing::debug!(%error, "client closed the adapter's output");
        }
    }

    /// Runs `last` with the output locked, so no line is cut short when it ends the process.
    pub(crate) fn finally<R>(&self, last: impl FnOnce() -> R) -> R {
        let _out = locked(&self.out);

        last()
    }

    /// Tells dune how to resume this session after a restart.
    pub fn resume_token(&self, session: &str, token: &str) {
        self.update(
            session,
            json!({"sessionUpdate": "session_info_update", "_meta": {"dune": {"resume": token}}}),
        );
    }

    /// `session/update` for `session`.
    pub fn update(&self, session: &str, update: Value) {
        self.send(&json!({
            "jsonrpc": "2.0",
            "method": "session/update",
            "params": {"sessionId": session, "update": update},
        }));
    }

    /// Asks the client to pick a permission option; `answer` gets the chosen option id (`None`
    /// when cancelled) and the whole result.
    pub fn ask_permission(
        &self,
        session: &str,
        tool_call: Value,
        options: Value,
        answer: impl FnOnce(Option<String>, &Value) + Send + 'static,
    ) {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let callback = move |result: Value| {
            let outcome = &result["outcome"];
            let chosen = (outcome["outcome"] == "selected")
                .then(|| outcome["optionId"].as_str().unwrap_or_default().to_owned());

            answer(chosen, &result);
        };

        locked(&self.waiting).insert(id, Box::new(callback));
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "session/request_permission",
            "params": {"sessionId": session, "toolCall": tool_call, "options": options},
        }));
    }

    /// Hands the client's answer to one of our requests to whoever asked.
    pub(crate) fn resolve(&self, id: &Value, result: Option<Value>) {
        let callback = id.as_u64().and_then(|id| locked(&self.waiting).remove(&id));

        if let Some(callback) = callback {
            callback(result.unwrap_or_else(|| json!({"outcome": {"outcome": "cancelled"}})));
        }
    }

    pub(crate) fn reply(&self, id: &Value, result: Result<Value, String>) {
        match result {
            Ok(result) => self.send(&json!({"jsonrpc": "2.0", "id": id, "result": result})),
            Err(message) => self.reply_error(id, SERVER_ERROR, &message),
        }
    }

    pub(crate) fn reply_error(&self, id: &Value, code: i64, message: &str) {
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {"code": code, "message": message},
        }));
    }
}

/// Standard allow/always/reject options.
pub fn permission_options() -> Value {
    json!([
        {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
        {"optionId": "always", "name": "Always allow", "kind": "allow_always"},
        {"optionId": "reject", "name": "Reject", "kind": "reject_once"}
    ])
}
