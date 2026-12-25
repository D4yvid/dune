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

use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use self::control::{control_request, try_write_line, write_line};
use self::translate::{OnEnd, Translate};
use self::turn::{Turn, end_turn};
use crate::serve::{EngineExit, Started};
use crate::{AcpOut, AdapterError, Backend, Choice, Done, locked};

/// How long `claude` may outlive its stdout before it is killed.
const EXIT_GRACE: Duration = Duration::from_secs(5);
const EXIT_POLL: Duration = Duration::from_millis(50);

/// How a session's `claude` is started and watched.
pub(crate) struct Launch<'a> {
    pub(crate) program: &'a Path,
    /// The session folder; the adapter's own when missing.
    pub(crate) cwd: Option<&'a Path>,
    pub(crate) on_exit: Option<EngineExit>,
}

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
}

impl Claude {
    pub(crate) fn start(
        acp: AcpOut,
        session: &str,
        launch: Launch<'_>,
        choice: &Choice,
    ) -> Result<Started, AdapterError> {
        let mut command = Command::new(launch.program);

        command
            .args(args::claude_args(choice))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());

        if let Some(cwd) = launch.cwd.filter(|cwd| cwd.is_dir()) {
            command.current_dir(cwd);
        }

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

/// `claude`'s exit status; 1 when it died by a signal or cannot be read. One that outlives its
/// stdout by `EXIT_GRACE` is killed. The `child` lock is never held across a wait.
fn exit_code(claude: &Weak<Claude>) -> i32 {
    let Some(me) = claude.upgrade() else {
        return 1;
    };

    let deadline = Instant::now() + EXIT_GRACE;

    loop {
        let polled = locked(&me.child).try_wait();

        match polled {
            Ok(Some(status)) => return status.code().unwrap_or(1),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(EXIT_POLL),
            Ok(None) => break,
            Err(error) => {
                tracing::warn!(%error, "cannot read claude's exit status");

                return 1;
            }
        }
    }

    tracing::warn!("claude closed its stdout but lingers: killing it");

    stop(&mut locked(&me.child))
}

/// Kills `child` and reaps it (at once, once killed); its exit status, 1 for a signal.
fn stop(child: &mut Child) -> i32 {
    // A child that exited just before the kill still has its own status to reap.
    if let Err(error) = child.kill() {
        tracing::debug!(%error, "claude was already gone");
    }

    child
        .wait()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(1)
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

        if let Err(error) = locked(&self.child).kill() {
            tracing::debug!(%error, "claude was already gone");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopping_a_claude_that_just_exited_reports_its_own_status() {
        let mut child = Command::new("/bin/sh")
            .args(["-c", "exit 7"])
            .spawn()
            .unwrap();

        // It exits between the last poll and the kill: unreaped, its status still waits.
        std::thread::sleep(Duration::from_millis(300));

        assert_eq!(stop(&mut child), 7);
    }
}
