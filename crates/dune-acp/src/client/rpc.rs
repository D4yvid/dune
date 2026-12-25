// Adapted from moe (crates/moe-acp/src/lib.rs), AGPL-3.0-only.
//! Request ids, the pending table and the writer task.

use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError, Weak};

use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::net::unix::OwnedWriteHalf;
use tokio::sync::{mpsc, oneshot};

use super::AcpError;

pub type Reply = oneshot::Receiver<Result<Value, AcpError>>;
type Responder = oneshot::Sender<Result<Value, AcpError>>;

/// Why the connection ended.
#[derive(Clone)]
pub(super) enum Closed {
    /// The holder sent its exit frame.
    Exited,
    /// The connection was lost without one.
    Disconnected(String),
}

impl Closed {
    fn error(&self) -> AcpError {
        match self {
            Self::Exited => AcpError::Exited,
            Self::Disconnected(reason) => AcpError::Socket(io::Error::new(
                io::ErrorKind::ConnectionReset,
                reason.clone(),
            )),
        }
    }
}

pub(super) struct Inner {
    outbox: mpsc::UnboundedSender<String>,
    next: AtomicU64,
    pub(super) seq: AtomicU64,
    closed: Mutex<Option<Closed>>,
    pending: Mutex<HashMap<u64, Responder>>,
}

/// The first request id: microseconds since the epoch (below 2^53, so JS agents keep it exact),
/// so ids never repeat across daemon restarts and an old response is an orphan.
fn id_base() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_micros()).ok())
        .unwrap_or(1)
}

pub(super) async fn flat(reply: Reply) -> Result<Value, AcpError> {
    reply.await.unwrap_or(Err(AcpError::Exited))
}

impl Inner {
    pub(super) fn new(seq: u64) -> (std::sync::Arc<Self>, mpsc::UnboundedReceiver<String>) {
        let (outbox, receiver) = mpsc::unbounded_channel();
        let inner = std::sync::Arc::new(Self {
            outbox,
            next: AtomicU64::new(id_base()),
            seq: AtomicU64::new(seq),
            closed: Mutex::new(None),
            pending: Mutex::new(HashMap::new()),
        });

        (inner, receiver)
    }

    fn pending(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Responder>> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues a line for the writer task; returns at once.
    pub(super) fn send(&self, value: &Value) {
        let _ = self.outbox.send(value.to_string());
    }

    fn closed(&self) -> Option<Closed> {
        self.closed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn request(&self, method: &str, params: Value) -> Reply {
        self.request_tracked(method, params).1
    }

    /// [`request`](Self::request), with the request id it sent.
    pub(super) fn request_tracked(&self, method: &str, params: Value) -> (u64, Reply) {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();

        if let Some(closed) = self.closed() {
            let _ = tx.send(Err(closed.error()));

            return (id, rx);
        }

        self.pending().insert(id, tx);
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));

        // `fail` records the reason before it drains, so a drain that raced the insert is seen here.
        if let Some(closed) = self.closed()
            && let Some(tx) = self.pending().remove(&id)
        {
            let _ = tx.send(Err(closed.error()));
        }

        (id, rx)
    }

    /// Resolves the request `id`; false when no such request is pending.
    pub(super) fn resolve(&self, id: u64, result: Result<Value, AcpError>) -> bool {
        let Some(tx) = self.pending().remove(&id) else {
            return false;
        };

        let _ = tx.send(result);

        true
    }

    /// The connection is gone: later requests fail at once and the pending ones now.
    pub(super) fn fail(&self, closed: &Closed) {
        *self.closed.lock().unwrap_or_else(PoisonError::into_inner) = Some(closed.clone());

        for (_, tx) in self.pending().drain() {
            let _ = tx.send(Err(closed.error()));
        }
    }
}

/// Writes queued lines until the client is dropped, then closes the write side.
pub(super) async fn write_loop(
    weak: Weak<Inner>,
    mut outbox: mpsc::UnboundedReceiver<String>,
    mut write: OwnedWriteHalf,
) {
    while let Some(mut line) = outbox.recv().await {
        line.push('\n');

        if let Err(error) = write.write_all(line.as_bytes()).await {
            if let Some(inner) = weak.upgrade() {
                inner.fail(&Closed::Disconnected(error.to_string()));
            }

            return;
        }
    }

    let _ = write.shutdown().await;
}
