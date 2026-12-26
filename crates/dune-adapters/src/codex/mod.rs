// Adapted from moe (crates/moe-adapters/src/codex.rs), AGPL-3.0-only.
//! `dune acp codex`: Codex through `codex app-server` (JSON-RPC on stdio).
//!
//! One app-server per ACP session: `initialize`, `initialized`, then `thread/start` (or
//! `thread/resume` with the resume token, the thread id). Each prompt is a `turn/start`, whose
//! `turn/completed` answers it; `turn/steer` joins the running turn and `turn/interrupt` stops
//! it. The reader thread translates the app-server's notifications into ACP updates.
//!
//! Locks: `turn`, `model` and `models` are each taken alone, and the `rpc` locks and `child`
//! are leaves. No lock is held across a write to the app-server, a wait on it, or a callback.

mod approval;
mod backend;
mod command;
mod exit;
mod items;
mod models;
mod quota;
mod rpc;
mod translate;
mod turn;

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use serde_json::{Value, json};

use self::exit::Ended;
use self::rpc::{CALL_LIMIT, Rpc};
use self::translate::Translate;
use self::turn::Turn;
use crate::launch::{EngineExit, Launch, Started};
use crate::{AcpOut, AdapterError, Choice, child, locked, mcp_config};

/// How long `model/list` may take before the models cache is read instead.
const MODELS_LIMIT: Duration = Duration::from_secs(10);

pub(crate) struct Codex {
    /// This adapter, for the callbacks of its own requests.
    this: Weak<Codex>,
    acp: AcpOut,
    session: String,
    rpc: Rpc,
    child: Mutex<Child>,
    /// The thread id, set once the thread is open (before any prompt).
    thread: OnceLock<String>,
    turn: Mutex<Turn>,
    /// The session's model pick, sent with each turn.
    model: Mutex<Option<String>>,
    /// The models Codex offers, as ACP `SessionModelState`.
    models: Mutex<Value>,
    /// Set when the adapter itself stops the app-server: its exit is then no failure.
    closing: AtomicBool,
    /// Raised once the reader handled the app-server's exit.
    ended: Ended,
}

impl Codex {
    pub(crate) fn start(
        acp: AcpOut,
        session: &str,
        launch: Launch<'_>,
        choice: &Choice,
    ) -> Result<Started, AdapterError> {
        // One folder for both the process and the thread.
        let folder = launch.folder()?;
        let mut command = Command::new(launch.program);

        command
            .arg("app-server")
            .current_dir(&folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());

        let child = command.spawn()?;

        tracing::info!(program = %launch.program.display(), "codex app-server started");

        Self::run(acp, session, child, &folder, launch.on_exit, choice)
    }

    /// Drives the app-server `child` just started: reads its stdout, then opens the thread.
    fn run(
        acp: AcpOut,
        session: &str,
        mut child: Child,
        folder: &Path,
        on_exit: Option<EngineExit>,
        choice: &Choice,
    ) -> Result<Started, AdapterError> {
        let missing = |pipe: &str| AdapterError::Backend(format!("codex has no {pipe}"));
        let stdin = child.stdin.take().ok_or_else(|| missing("stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| missing("stdout"))?;
        let me = Arc::new_cyclic(|this| Self {
            this: this.clone(),
            acp: acp.clone(),
            session: session.to_owned(),
            rpc: Rpc::new(stdin),
            child: Mutex::new(child),
            thread: OnceLock::new(),
            turn: Mutex::new(Turn::default()),
            model: Mutex::new(choice.model.clone()),
            models: Mutex::new(Value::Null),
            closing: AtomicBool::new(false),
            ended: Ended::default(),
        });

        let on_end = me.on_end(on_exit);

        translate::read(
            stdout,
            Arc::downgrade(&me),
            Translate::new(acp, session),
            on_end,
        )?;

        let thread = match me.open(folder, choice) {
            Ok(thread) => thread,
            Err(error) => {
                // Still unreported: codex exits but a descendant keeps its stdin and stdout
                // open, so there is no EPIPE and no EOF; the call times out after `CALL_LIMIT`
                // and the exit is taken for the adapter's own stop.
                me.await_exit();

                return Err(error);
            }
        };

        let models = me.list_models();

        *locked(&me.models) = models;

        Ok(Started {
            backend: me,
            resume: Some(thread),
        })
    }

    /// `initialize`, `initialized`, then the thread: its id, the resume token.
    fn open(&self, folder: &Path, choice: &Choice) -> Result<String, AdapterError> {
        let client = json!({"name": "dune", "version": env!("CARGO_PKG_VERSION")});

        self.rpc
            .call("initialize", json!({"clientInfo": client}), CALL_LIMIT)?;
        self.rpc.notify("initialized");

        let (method, params) = thread_params(folder, choice);

        tracing::info!(method, "opening the codex thread");

        let answer = self.rpc.call(method, params, CALL_LIMIT)?;
        let thread = answer["thread"]["id"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| AdapterError::Backend(format!("codex {method}: no thread id")))?;

        tracing::info!(%thread, "codex thread ready");
        self.thread.get_or_init(|| thread.clone());

        Ok(thread)
    }

    /// `model/list`, else the CLI's cache of it.
    fn list_models(&self) -> Value {
        let listed = match self.rpc.call("model/list", json!({}), MODELS_LIMIT) {
            Ok(list) => models::from_list(&list),
            Err(error) => {
                tracing::warn!(%error, "codex model/list failed; trying its models cache");

                Value::Null
            }
        };

        if models::listed(&listed) {
            return listed;
        }

        models::codex_home()
            .and_then(|home| models::from_cache(&home))
            .unwrap_or(listed)
    }

    fn thread_id(&self) -> &str {
        self.thread.get().map_or("", String::as_str)
    }

    /// Codex named the running turn: a cancel that came first interrupts it now.
    pub(super) fn turn_started(&self, id: &str) {
        let interrupt = locked(&self.turn).started(id);

        if let Some(turn) = interrupt {
            self.interrupt(&turn);
        }
    }

    fn interrupt(&self, turn: &str) {
        tracing::info!(turn, "interrupting codex");

        let params = json!({"threadId": self.thread_id(), "turnId": turn});

        self.rpc.request(
            "turn/interrupt",
            params,
            Box::new(|result| {
                if let Err(error) = result {
                    tracing::debug!(%error, "codex refused the interrupt");
                }
            }),
        );
    }

    /// Shows the held usage-limit error as a chat line: nothing will carry it to the daemon.
    pub(super) fn show_held_quota(&self) {
        let held = locked(&self.turn).take_quota();

        if let Some(message) = held {
            self.acp.update(
                &self.session,
                json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text",
                    "text": format!("\n\n**Codex:** {message}\n")}}),
            );
        }
    }
}

/// `thread/start`, or `thread/resume` with the resume token: no approvals, full access, the
/// user's hooks off (a stalled hook blocks the turn), and the harness instructions.
fn thread_params(folder: &Path, choice: &Choice) -> (&'static str, Value) {
    let mut params = json!({
        "cwd": folder.to_string_lossy(),
        "approvalPolicy": "never",
        "sandbox": "danger-full-access",
        "config": {"features": {"hooks": false}},
    });

    if let Some(servers) = mcp_config::codex_servers(&choice.mcp_servers) {
        params["config"]["mcp_servers"] = servers;
    }

    if let Some(instructions) = &choice.instructions {
        params["developerInstructions"] = json!(instructions);
    }

    match &choice.resume {
        Some(thread) => {
            params["threadId"] = json!(thread);

            ("thread/resume", params)
        }
        None => ("thread/start", params),
    }
}

#[cfg(test)]
mod start_tests;

impl Drop for Codex {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::SeqCst);
        // Killed and reaped: a codex dropped after a failed setup leaves no zombie.
        child::stop(&mut locked(&self.child));
    }
}
