// Adapted from moe (crates/moe-adapters/src/lib.rs), AGPL-3.0-only.
//! The ACP frame: reads requests from the client and routes them to the session backends.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::claude::{Claude, Launch};
use crate::fake::Fake;
use crate::which::which;
use crate::{AcpOut, AdapterError, AdapterKind, Backend, Choice, Done};

const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;

/// A backend that just started, and the resume token to announce once the client knows its id.
pub(crate) struct Started {
    pub(crate) backend: Arc<dyn Backend>,
    pub(crate) resume: Option<String>,
}

/// Called with the engine's exit status when it exits on its own.
pub type EngineExit = Arc<dyn Fn(i32) + Send + Sync>;

/// How an adapter finds and watches its engine.
#[derive(Clone, Default)]
pub struct ServeOptions {
    /// Where the engine binary is looked up; `None` reads `PATH`.
    pub search_path: Option<OsString>,
    /// Runs when an engine exits on its own (`dune acp` exits with its status); `None` only
    /// fails the running prompt.
    pub on_engine_exit: Option<EngineExit>,
}

/// Runs an adapter until the client closes its input.
pub fn serve(
    kind: AdapterKind,
    input: impl BufRead,
    output: impl Write + Send + 'static,
) -> Result<(), AdapterError> {
    serve_with(kind, ServeOptions::default(), input, output)
}

/// `serve` with explicit options.
pub fn serve_with(
    kind: AdapterKind,
    options: ServeOptions,
    input: impl BufRead,
    output: impl Write + Send + 'static,
) -> Result<(), AdapterError> {
    tracing::info!(kind = kind.as_str(), "adapter starting");

    let program = engine(kind, &options)?;
    let mut server = Server {
        kind,
        acp: AcpOut::new(output),
        sessions: HashMap::new(),
        created: 0,
        program,
        on_engine_exit: options.on_engine_exit,
    };

    server.run(input)?;

    tracing::info!(kind = kind.as_str(), "client closed stdin; adapter exiting");

    Ok(())
}

/// The engine binary `kind` drives, found before any input is read.
fn engine(kind: AdapterKind, options: &ServeOptions) -> Result<Option<PathBuf>, AdapterError> {
    let name = match kind {
        AdapterKind::Claude => "claude",
        AdapterKind::Codex | AdapterKind::Fake => return Ok(None),
    };

    which(name, options.search_path.as_deref())
        .map(Some)
        .ok_or(AdapterError::NotFound("claude-code"))
}

struct Server {
    kind: AdapterKind,
    acp: AcpOut,
    sessions: HashMap<String, Arc<dyn Backend>>,
    created: u64,
    program: Option<PathBuf>,
    on_engine_exit: Option<EngineExit>,
}

impl Server {
    fn run(&mut self, mut input: impl BufRead) -> Result<(), AdapterError> {
        let mut raw = Vec::new();

        loop {
            raw.clear();

            if input.read_until(b'\n', &mut raw)? == 0 {
                return Ok(());
            }

            // Invalid UTF-8 becomes replacement characters: it fails to parse, and is skipped.
            let line = String::from_utf8_lossy(&raw);

            match serde_json::from_str::<Value>(line.trim()) {
                Ok(message) => self.handle(&message),
                Err(_) => tracing::debug!("non-JSON line from the client"),
            }
        }
    }

    fn handle(&mut self, message: &Value) {
        if !message.is_object() {
            tracing::debug!("a message that is not a JSON object was skipped");

            return;
        }

        let params = &message["params"];
        let id = message
            .get("id")
            .filter(|id| id.is_string() || id.is_number());

        match (message["method"].as_str(), id) {
            (Some(method), Some(id)) => self.request(method, id, params),
            (Some(method), None) => self.notification(method, params),
            (None, Some(id)) if is_response(message) => {
                self.acp.resolve(id, message.get("result").cloned());
            }
            (None, Some(id)) => self.acp.reply_error(id, INVALID_REQUEST, "invalid request"),
            (None, None) => tracing::debug!("a message without a method or an id was skipped"),
        }
    }

    fn request(&mut self, method: &str, id: &Value, params: &Value) {
        match method {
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

        let cwd = params["cwd"].as_str().map(Path::new);

        match self.start(&session, cwd, &choice) {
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

    fn start(
        &self,
        session: &str,
        cwd: Option<&Path>,
        choice: &Choice,
    ) -> Result<Started, AdapterError> {
        match (self.kind, &self.program) {
            (AdapterKind::Fake, _) => {
                Ok(Fake::start(self.acp.clone(), session, self.created, choice))
            }
            (AdapterKind::Claude, Some(program)) => {
                let launch = Launch {
                    program,
                    cwd,
                    on_exit: self.engine_exit(),
                };

                Claude::start(self.acp.clone(), session, launch, choice)
            }
            (AdapterKind::Claude, None) => Err(AdapterError::NotFound("claude-code")),
            (AdapterKind::Codex, _) => Err(AdapterError::NotImplemented("codex")),
        }
    }

    /// The engine-exit hook, run with the client output locked: a reply being written when
    /// the engine exits is finished first.
    fn engine_exit(&self) -> Option<EngineExit> {
        let hook = self.on_engine_exit.clone()?;
        let acp = self.acp.clone();

        Some(Arc::new(move |status| acp.finally(|| hook(status))))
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

/// A reply to one of our requests carries a `result` or an `error`.
fn is_response(message: &Value) -> bool {
    message.get("result").is_some() || message.get("error").is_some()
}

fn blocks(params: &Value) -> Vec<Value> {
    params["prompt"].as_array().cloned().unwrap_or_default()
}
