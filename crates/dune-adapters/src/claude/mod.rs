// Adapted from moe (crates/moe-adapters/src/claude.rs), AGPL-3.0-only.
//! `dune acp claude`: Claude Code through its stream-json protocol.
//!
//! One `claude -p` process per ACP session. Prompts and steers are stream-json user lines on its
//! stdin; its stdout is translated into ACP updates on a reader thread. The turn state machine
//! lives in `turn.rs`, the lock order in `steer.rs`.

mod args;
mod control;
mod models;
mod steer;
mod tools;
mod translate;
mod translate_result;
mod translate_stream;
mod turn;

use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use serde_json::{Value, json};
use tempfile::NamedTempFile;

use self::control::{control_request, try_write_line, write_line};
use self::translate::{OnEnd, Translate};
use self::turn::{Turn, end_turn};
use crate::launch::{EngineExit, Launch, Started};
use crate::{AcpOut, AdapterError, Backend, Choice, Done, child, locked, mcp_config};

pub(crate) struct Claude {
    model: Mutex<Option<String>>,
    mode: Mutex<Option<String>>,
    stdin: Mutex<ChildStdin>,
    /// Orders steer and cancel writes. Lock order: `order` → `turn`; `stdin` is a leaf.
    order: Mutex<()>,
    child: Mutex<Child>,
    turn: Arc<Mutex<Turn>>,
    /// Set when the adapter itself stops `claude`: its exit is then no failure.
    closing: Arc<AtomicBool>,
    /// Set when `claude`'s stdout closed: a later prompt fails at once.
    ended: Arc<AtomicBool>,
    /// The MCP config file `claude` reads, with the token in it. It is unlinked when `claude`
    /// announces its session (`system/init`: the config is read by then), or at the latest when
    /// the backend drops.
    mcp_config: Mutex<Option<NamedTempFile>>,
}

impl Claude {
    pub(crate) fn start(
        acp: AcpOut,
        session: &str,
        launch: Launch<'_>,
        choice: &Choice,
    ) -> Result<Started, AdapterError> {
        let folder = launch.folder()?;
        let mcp_config = mcp_config::write_claude_config(&choice.mcp_servers, &folder)?;
        let mut command = Command::new(launch.program);

        command
            .args(args::claude_args(choice, mcp_config.path()))
            // dune's tools wait long (env_build, task_wait): never cut them off at the default.
            .env("MCP_TOOL_TIMEOUT", mcp_config::CLAUDE_TOOL_TIMEOUT_MS)
            .current_dir(&folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());

        let mut child = command.spawn()?;
        let missing = |pipe: &str| AdapterError::Backend(format!("claude has no {pipe}"));
        let stdin = child.stdin.take().ok_or_else(|| missing("stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| missing("stdout"))?;

        tracing::info!(program = %launch.program.display(), "claude started");

        let me = Arc::new(Self {
            model: Mutex::new(choice.model.clone()),
            mode: Mutex::new(choice.permission_mode.clone()),
            stdin: Mutex::new(stdin),
            order: Mutex::new(()),
            child: Mutex::new(child),
            turn: Arc::new(Mutex::new(Turn::default())),
            closing: Arc::new(AtomicBool::new(false)),
            ended: Arc::new(AtomicBool::new(false)),
            mcp_config: Mutex::new(Some(mcp_config)),
        });

        let on_end = me.on_end(launch.on_exit);

        translate::read(
            stdout,
            Arc::downgrade(&me),
            Translate::new(acp, session),
            on_end,
        )?;

        Ok(Started {
            backend: me,
            resume: None,
        })
    }

    /// Unlinks the MCP config file: `claude` has read it.
    fn release_mcp_config(&self) {
        drop(locked(&self.mcp_config).take());
    }

    /// When stdout closes: fail the running prompt, then, unless the adapter stopped `claude`
    /// itself, report its exit status.
    fn on_end(self: &Arc<Self>, on_exit: Option<EngineExit>) -> OnEnd {
        let weak = Arc::downgrade(self);
        let turn = Arc::clone(&self.turn);
        let closing = Arc::clone(&self.closing);
        let ended = Arc::clone(&self.ended);

        Box::new(move || {
            tracing::warn!("claude exited");
            // Before failing the turn: a prompt that begins after this sees it.
            ended.store(true, Ordering::SeqCst);
            end_turn(&turn);

            if closing.load(Ordering::SeqCst) {
                return;
            }

            if let Some(on_exit) = on_exit {
                on_exit(exit_code(&weak));
            }
        })
    }

    /// Switching model or permission mode mid-session goes through the control protocol.
    fn apply_choice(&self, choice: &Choice) {
        if let Some(model) = &choice.model {
            let request = json!({"subtype": "set_model", "model": model});

            self.switch(&self.model, model, "model", request);
        }

        if let Some(mode) = &choice.permission_mode {
            let request = json!({"subtype": "set_permission_mode", "mode": mode});

            self.switch(&self.mode, mode, "mode", request);
        }
    }

    /// Sends `request` when `wanted` is not what `current` holds.
    fn switch(&self, current: &Mutex<Option<String>>, wanted: &str, kind: &str, request: Value) {
        let mut current = locked(current);

        if current.as_deref() != Some(wanted) {
            tracing::info!(kind, wanted, "claude switches");
            write_line(&self.stdin, &control_request(kind, request));
            *current = Some(wanted.to_owned());
        }
    }
}

/// `claude`'s exit status (see `exit_status`); 1 when the adapter already let it go.
fn exit_code(claude: &Weak<Claude>) -> i32 {
    claude
        .upgrade()
        .map_or(1, |me| child::exit_status(&me.child, "claude"))
}

impl Backend for Claude {
    fn prompt(&self, blocks: &[Value], choice: &Choice, done: Done) {
        let uuid = steer::uuid4();
        let refused = locked(&self.turn).begin(done, &uuid).err();

        if let Some((done, reason)) = refused {
            done(Err(reason.to_owned()));

            return;
        }

        self.apply_choice(choice);

        let written = try_write_line(&self.stdin, &steer::prompt_line(&uuid, blocks));
        // A dead claude never answers, and the write only fails with EPIPE when nobody else
        // holds the pipe's read end, so ask the child too.
        let exited = self.ended.load(Ordering::SeqCst)
            || matches!(locked(&self.child).try_wait(), Ok(Some(_)));

        if written.is_err() || exited {
            tracing::warn!(error = ?written.err(), exited, "prompt to claude failed: it is gone");
            end_turn(&self.turn);
        }
    }

    fn cancel(&self) {
        self.cancel_turn();
    }

    fn models(&self) -> Value {
        models::models(locked(&self.model).clone())
    }

    fn steer(&self, blocks: &[Value], message_index: Option<u64>, reply: Done) {
        self.steer_turn(blocks, message_index, reply);
    }
}

impl Drop for Claude {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::SeqCst);
        // Killed and reaped: a claude dropped after a failed start leaves no zombie.
        child::stop(&mut locked(&self.child));
    }
}
