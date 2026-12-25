// Adapted from moe (crates/moe-acp/src/hold.rs), AGPL-3.0-only.
//! The threads that move the agent's bytes: stdin pump, stdout journaler, stderr tail and the
//! exit watcher.

use std::io::{BufReader, Read, Write};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use super::lines::{Item, Overflow, read_capped};
use super::protocol::{exit_frame, line_frame, oversized_marker};
use super::state::Holder;
use super::{HoldError, LINE_CAP_BYTES, STDERR_TAIL_BYTES, STDOUT_DRAIN, spawn_thread};
use crate::process;

pub struct Pipes {
    pub stdin: ChildStdin,
    pub stdout: ChildStdout,
    pub stderr: ChildStderr,
    pub queue: Receiver<String>,
    pub pending: Arc<AtomicUsize>,
}

type Tail = Arc<Mutex<Vec<u8>>>;

/// Which output stream reached end of file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Eof {
    Stdout,
    Stderr,
}

/// Starts the four threads. `child` moves into the exit watcher, which reaps it.
pub fn start(holder: &Arc<Holder>, child: Child, pipes: Pipes) -> Result<(), HoldError> {
    let tail: Tail = Arc::default();
    let (eof_tx, eof_rx) = mpsc::channel::<Eof>();
    let Pipes {
        stdin,
        stdout,
        stderr,
        queue,
        pending,
    } = pipes;

    spawn_thread("dune-hold-stdin", move || {
        pump_stdin(&queue, &pending, stdin)
    })?;

    let journaler = holder.clone();
    let stdout_eof = eof_tx.clone();

    spawn_thread("dune-hold-stdout", move || {
        pump_stdout(&journaler, stdout);
        let _ = stdout_eof.send(Eof::Stdout);
    })?;

    let stderr_tail = tail.clone();

    let stderr_eof = eof_tx;

    spawn_thread("dune-hold-stderr", move || {
        collect_stderr(stderr, &stderr_tail);
        let _ = stderr_eof.send(Eof::Stderr);
    })?;

    let watcher = holder.clone();

    spawn_thread("dune-hold-watch", move || {
        watch_exit(&watcher, child, &tail, &eof_rx);
    })
}

fn pump_stdin(queue: &Receiver<String>, pending: &AtomicUsize, mut stdin: ChildStdin) {
    for line in queue {
        pending.fetch_sub(line.len(), Ordering::SeqCst);

        let written = stdin
            .write_all(line.as_bytes())
            .and_then(|()| stdin.write_all(b"\n"))
            .and_then(|()| stdin.flush());

        if let Err(error) = written {
            tracing::debug!(%error, "agent stdin closed");

            break;
        }
    }
}

fn pump_stdout(holder: &Holder, stdout: ChildStdout) {
    let mut reader = BufReader::new(stdout);

    loop {
        let line = match read_capped(&mut reader, LINE_CAP_BYTES, Overflow::Drain) {
            Ok(Some(Item::Line(line))) => line,
            Ok(Some(Item::Oversized { bytes, head })) => {
                tracing::warn!(bytes, "agent line over the cap; journaling a marker");

                oversized_marker(bytes, &head)
            }
            Ok(None) | Err(_) => break,
        };

        if !journal_line(holder, line) {
            break;
        }
    }
}

/// Journals a line and forwards it to the attached client. `false` once the agent has exited.
fn journal_line(holder: &Holder, line: String) -> bool {
    let (seq, target) = {
        let mut state = holder.lock();

        if state.exit.is_some() {
            return false;
        }

        state.last_activity = Instant::now();

        (state.journal.push(line.clone()), state.target())
    };

    holder.write_client(target, &line_frame(seq, &line));

    true
}

/// Keeps the last [`STDERR_TAIL_BYTES`] of stderr.
fn collect_stderr(mut stderr: ChildStderr, tail: &Mutex<Vec<u8>>) {
    let mut buf = [0u8; 4096];

    while let Ok(read) = stderr.read(&mut buf) {
        if read == 0 {
            break;
        }

        let mut kept = tail.lock().unwrap_or_else(PoisonError::into_inner);

        kept.extend_from_slice(&buf[..read]);

        if kept.len() > STDERR_TAIL_BYTES {
            let excess = kept.len() - STDERR_TAIL_BYTES;

            kept.drain(..excess);
        }
    }
}

fn tail_text(tail: &Mutex<Vec<u8>>) -> String {
    let bytes = tail.lock().unwrap_or_else(PoisonError::into_inner);
    // A cut may have split a character: skip its continuation bytes.
    let start = bytes
        .iter()
        .position(|byte| byte & 0b1100_0000 != 0b1000_0000)
        .unwrap_or(bytes.len());

    String::from_utf8_lossy(&bytes[start..]).trim().to_owned()
}

/// Waits for the agent itself (not stdout's EOF: a background child that kept the pipe would hide
/// the exit forever), kills what it left behind, reaps it and delivers the exit.
fn watch_exit(holder: &Holder, child: Child, tail: &Mutex<Vec<u8>>, eof_rx: &Receiver<Eof>) {
    reap(holder, child);

    drain(eof_rx);
    deliver_exit(holder, &tail_text(tail));
}

/// Waits for both streams to end, within one [`STDOUT_DRAIN`] budget: the exit must not overtake
/// the last lines or the last of stderr.
fn drain(eof_rx: &Receiver<Eof>) {
    let deadline = Instant::now() + STDOUT_DRAIN;
    let mut seen = Vec::new();

    while seen.len() < 2 {
        let left = deadline.saturating_duration_since(Instant::now());

        match eof_rx.recv_timeout(left) {
            Ok(eof) => seen.push(eof),
            Err(_) => {
                tracing::warn!(?seen, "agent exited but an output pipe is still held open");

                return;
            }
        }
    }
}

/// Waits for the agent to exit, kills what it left behind and reaps it.
fn reap(holder: &Holder, mut child: Child) {
    // Waiting without reaping keeps the group id ours while the leftovers are killed.
    if let Err(error) = process::wait_exited_without_reaping(child.id()) {
        tracing::warn!(%error, "could not observe the agent process");
    }

    holder.group.kill();

    let status = holder.group.reap(|| child.wait());

    tracing::info!(?status, "agent exited");
}

fn deliver_exit(holder: &Holder, tail: &str) {
    let (target, unlinked) = {
        let mut state = holder.lock();

        state.exit = Some((tail.to_owned(), Instant::now()));

        // Unlinked before the notice goes out, so a liveness check right after sees the agent as
        // gone. With no client the socket stays: a daemon that comes back can still collect it.
        let unlinked = state.client.is_some();

        if unlinked {
            holder.close_and_remove();
        }

        (state.target(), unlinked)
    };

    let sent = holder.write_client(target, &exit_frame(tail));

    // Nobody can attach to an unlinked socket to collect the exit, even if this write failed.
    holder.lock().delivered |= sent || unlinked;
    holder.wake();
}
