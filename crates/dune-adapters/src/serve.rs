// Adapted from moe (crates/moe-adapters/src/lib.rs), AGPL-3.0-only.
//! The ACP frame: reads requests from the client and routes them to the session backends.

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::fake::Fake;
use crate::{AcpOut, AdapterError, AdapterKind, Backend, Choice, Done};

const METHOD_NOT_FOUND: i64 = -32601;

/// A backend that just started, and the resume token to announce once the client knows its id.
pub(crate) struct Started {
    pub(crate) backend: Arc<dyn Backend>,
    pub(crate) resume: Option<String>,
}

/// Runs an adapter until the client closes its input.
pub fn serve(
    kind: AdapterKind,
    input: impl BufRead,
    output: impl Write + Send + 'static,
) -> Result<(), AdapterError> {
    tracing::info!(kind = kind.as_str(), "adapter starting");

    let mut server = Server {
        kind,
        acp: AcpOut::new(output),
        sessions: HashMap::new(),
        created: 0,
    };

    server.run(input)?;

    tracing::info!(kind = kind.as_str(), "client closed stdin; adapter exiting");

    Ok(())
}

struct Server {
    kind: AdapterKind,
    acp: AcpOut,
    sessions: HashMap<String, Arc<dyn Backend>>,
    created: u64,
}

impl Server {
    fn run(&mut self, input: impl BufRead) -> Result<(), AdapterError> {
        for line in input.lines() {
            let line = line?;

            match serde_json::from_str::<Value>(line.trim()) {
                Ok(message) => self.handle(&message),
                Err(_) => tracing::debug!("non-JSON line from the client"),
            }
        }

        Ok(())
    }

    fn handle(&mut self, message: &Value) {
        let method = message["method"].as_str().unwrap_or_default();
        let params = &message["params"];

        let Some(id) = message.get("id").filter(|id| !id.is_null()) else {
            self.notification(method, params);

            return;
        };

        match method {
            "" => self.acp.resolve(id, message.get("result").cloned()),
            "initialize" => self.initialize(id),
            "session/new" => self.new_session(id, params),
            "session/prompt" => self.prompt(id, params),
            "_dune/steer" => self.steer(id, params),
            other => {
                let reason = format!("method not supported: {other}");

                self.acp.reply_error(id, METHOD_NOT_FOUND, &reason);
            }
        }
    }

    fn notification(&self, method: &str, params: &Value) {
        if method == "session/cancel" {
            if let Some(backend) = self.backend(params) {
                backend.cancel();
            }
        } else {
            tracing::debug!(method, "notification ignored");
        }
    }

    fn backend(&self, params: &Value) -> Option<&Arc<dyn Backend>> {
        self.sessions
            .get(params["sessionId"].as_str().unwrap_or_default())
    }

    fn initialize(&self, id: &Value) {
        self.acp.reply(
            id,
            Ok(json!({
                "protocolVersion": 1,
                "agentCapabilities": {
                    "loadSession": false,
                    "promptCapabilities": {"image": true, "audio": false, "embeddedContext": true},
                },
                "agentInfo": {
                    "name": format!("dune-{}", self.kind.as_str()),
                    "version": env!("CARGO_PKG_VERSION"),
                },
                "authMethods": [],
            })),
        );
    }

    fn new_session(&mut self, id: &Value, params: &Value) {
        self.created += 1;

        let session = format!("{}-{}", self.kind.as_str(), self.created);
        let choice = Choice::from_meta(params);

        tracing::info!(?choice, "session/new");

        match self.start(&session, &choice) {
            Ok(started) => {
                let models = started.backend.models();

                self.sessions.insert(session.clone(), started.backend);
                self.acp
                    .reply(id, Ok(json!({"sessionId": session, "models": models})));

                if let Some(token) = started.resume {
                    self.acp.resume_token(&session, &token);
                }
            }
            Err(error) => {
                tracing::error!(%error, "backend failed to start");
                self.acp.reply(id, Err(error.to_string()));
            }
        }
    }

    fn start(&self, session: &str, choice: &Choice) -> Result<Started, AdapterError> {
        match self.kind {
            AdapterKind::Fake => Ok(Fake::start(self.acp.clone(), session, self.created, choice)),
            AdapterKind::Claude => Err(AdapterError::NotImplemented("claude")),
            AdapterKind::Codex => Err(AdapterError::NotImplemented("codex")),
        }
    }

    fn prompt(&self, id: &Value, params: &Value) {
        let choice = Choice::from_meta(params);

        self.route(id, params, |backend, blocks, done| {
            backend.prompt(&blocks, &choice, done);
        });
    }

    fn steer(&self, id: &Value, params: &Value) {
        let index = params["messageIndex"].as_u64();

        self.route(id, params, |backend, blocks, done| {
            backend.steer(&blocks, index, done);
        });
    }

    /// Hands a request to its session's backend, whose `Done` answers it.
    fn route(&self, id: &Value, params: &Value, call: impl FnOnce(&dyn Backend, Vec<Value>, Done)) {
        let Some(backend) = self.backend(params) else {
            self.unknown_session(id, params);

            return;
        };

        let acp = self.acp.clone();
        let reply = id.clone();

        call(
            backend.as_ref(),
            blocks(params),
            Box::new(move |result| acp.reply(&reply, result)),
        );
    }

    fn unknown_session(&self, id: &Value, params: &Value) {
        let session = params["sessionId"].as_str().unwrap_or_default();

        self.acp
            .reply(id, Err(format!("unknown session {session}")));
    }
}

fn blocks(params: &Value) -> Vec<Value> {
    params["prompt"].as_array().cloned().unwrap_or_default()
}
