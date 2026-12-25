// Adapted from moe (crates/moe-acp/src/hold.rs), AGPL-3.0-only.
//! State shared by the holder's threads.
//!
//! Writes to the attached client go through its own writer lock and never under the state
//! lock, so a client that stops reading (5 s write timeout) cannot delay anything else. `ctl`
//! closes the socket without needing the writer's lock, which unblocks a stuck write at once.

use std::io::Write;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use super::journal::Journal;
use super::socket::{self, SocketId};
use crate::process::AgentGroup;

/// Most bytes a client may have queued for an agent that is not reading its stdin.
pub const STDIN_BACKLOG_BYTES: usize = 64 << 20;

pub struct ClientConn {
    pub generation: u64,
    pub writer: Arc<Mutex<UnixStream>>,
    pub ctl: UnixStream,
}

/// Who a frame produced right now goes to; take it under the state lock, write after releasing it.
pub type Target = Option<(u64, Arc<Mutex<UnixStream>>)>;

pub struct State {
    pub journal: Journal,
    pub client: Option<ClientConn>,
    pub generation: u64,
    pub exit: Option<(String, Instant)>,
    pub delivered: bool,
    /// Last line to or from the agent: the idle TTL counts from here.
    pub last_activity: Instant,
}

impl State {
    pub fn new(journal_cap: usize) -> Self {
        Self {
            journal: Journal::new(journal_cap),
            client: None,
            generation: 0,
            exit: None,
            delivered: false,
            last_activity: Instant::now(),
        }
    }

    pub fn target(&self) -> Target {
        self.client
            .as_ref()
            .map(|client| (client.generation, client.writer.clone()))
    }
}

/// Lines for the agent's stdin, written by a single thread so a stuck agent blocks only it.
pub struct StdinQueue {
    tx: Sender<String>,
    pending: Arc<AtomicUsize>,
}

impl StdinQueue {
    pub fn new() -> (Self, Receiver<String>, Arc<AtomicUsize>) {
        let (tx, rx) = mpsc::channel();
        let pending = Arc::new(AtomicUsize::new(0));

        (
            Self {
                tx,
                pending: pending.clone(),
            },
            rx,
            pending,
        )
    }

    /// Queues a line; refuses once the agent is that far behind, or gone.
    pub fn send(&self, line: String) -> bool {
        let size = line.len();

        if self.pending.fetch_add(size, Ordering::SeqCst) + size > STDIN_BACKLOG_BYTES {
            self.pending.fetch_sub(size, Ordering::SeqCst);

            return false;
        }

        self.tx.send(line).is_ok()
    }
}

pub struct Holder {
    pub state: Mutex<State>,
    pub group: AgentGroup,
    pub stdin: StdinQueue,
    pub listener: Mutex<Option<UnixListener>>,
    pub sock: PathBuf,
    pub id: SocketId,
    pub connections: AtomicUsize,
    /// Serve only peers with this uid.
    pub client_uid: Option<u32>,
    /// Write end of the accept loop's wake-up pipe.
    pub wake: UnixStream,
}

impl Holder {
    pub fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the listening socket was closed (the exit was delivered, or a kill).
    pub fn listener_closed(&self) -> bool {
        self.listener
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_none()
    }

    /// Stops accepting and unlinks the socket, unless a newer holder owns that path now.
    pub fn close_and_remove(&self) {
        drop(
            self.listener
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take(),
        );
        socket::remove_if_same(&self.sock, self.id);
    }

    /// Detaches the client of `generation` (if it is still the attached one) and closes it.
    pub fn drop_client(&self, generation: u64) {
        let old = {
            let mut state = self.lock();

            if state
                .client
                .as_ref()
                .is_some_and(|client| client.generation == generation)
            {
                state.client.take()
            } else {
                None
            }
        };

        if let Some(client) = old {
            let _ = client.ctl.shutdown(std::net::Shutdown::Both);
            // Idle time counts from the moment nobody is attached.
            self.lock().last_activity = Instant::now();
        }
    }

    /// Wakes the accept loop so it re-checks whether the holder is done.
    pub fn wake(&self) {
        // Non-blocking: a full pipe already means a wake-up is pending.
        let _ = (&self.wake).write(&[1]);
    }

    /// Writes one frame to a client taken with [`State::target`]; one that cannot keep up is
    /// dropped (the journal still has what it missed).
    pub fn write_client(&self, target: Target, text: &str) -> bool {
        let Some((generation, writer)) = target else {
            return false;
        };

        let sent = send_line(
            &mut writer.lock().unwrap_or_else(PoisonError::into_inner),
            text,
        );

        if sent {
            return true;
        }

        tracing::warn!("client write failed; detaching it");
        self.drop_client(generation);

        false
    }
}

pub fn send_line(out: &mut UnixStream, text: &str) -> bool {
    let mut line = String::with_capacity(text.len() + 1);

    line.push_str(text);
    line.push('\n');

    out.write_all(line.as_bytes()).is_ok()
}
