// Adapted from moe (crates/moe-acp/src/lib.rs), AGPL-3.0-only.
//! Async ACP client attached to a session holder: JSON-RPC over the holder's Unix socket.
//!
//! Dropping the client closes its connection; the holder keeps the agent running. Use
//! [`AcpClient::kill`] to stop the agent.

mod dispatch;
mod rpc;
mod scan;
mod session;

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::mpsc;

use crate::hold::HOLD_PROTOCOL;
use rpc::Inner;
pub use rpc::Reply;

/// How long a holder gets to accept the attach and answer with its hello.
/// How long a holder gets to answer an attach.
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum AcpError {
    #[error("holder socket: {0}")]
    Socket(#[from] io::Error),
    #[error("agent exited")]
    Exited,
    #[error("the agent did not answer within {0:?}")]
    Timeout(Duration),
    #[error("{message}")]
    Rpc { code: i64, message: String },
    #[error("{0}")]
    Protocol(String),
    #[error("the holder speaks protocol v{0}, this daemon speaks v1")]
    HolderVersion(u32),
}

/// What the agent sends unasked, plus the bookkeeping of the attachment.
#[derive(Debug, PartialEq)]
pub enum AcpEvent {
    /// `session/update` params.
    Update(Value),
    /// `session/request_permission`: answer with [`AcpClient::respond`].
    Permission { id: Value, params: Value },
    /// A response whose id this client never sent (a turn that ended while the daemon was away).
    Orphan(Value),
    /// The holder seq of the last line handled, after the events of that line. A daemon persists
    /// its replay point from this event, once the line's events are folded and stored, and not
    /// from [`AcpClient::seq`], which runs ahead of what the consumer has handled.
    Seq(u64),
    /// The holder dropped an agent line over its cap (`_dune/oversized`); `bytes` is its size.
    /// The transcript has a gap here. A dropped response whose `id` is not in the first 1 KiB of
    /// the line (the marker's `head`) cannot be matched: its request stays pending and the
    /// consumer sees only this event, so it must end that turn by stop or timeout.
    Oversized { bytes: u64 },
    /// The agent ended and the holder sent its exit frame; the text is the stderr tail. The
    /// session needs a respawn. Terminal: nothing follows it.
    Exited(String),
    /// The connection was lost without an exit frame; the agent may be alive, so re-attach
    /// from the last persisted seq. Terminal: nothing follows it.
    Disconnected,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct HoldHello {
    pub v: u32,
    pub oldest: u64,
    pub last: u64,
}

/// The channel of events is unbounded, as the protocol brief requires: a consumer must drain it
/// promptly. Memory is bounded only by what the holder replays per attach (its journal, 64 MiB
/// by default) plus live output.
#[derive(Clone)]
pub struct AcpClient {
    inner: Arc<Inner>,
}

impl AcpClient {
    /// Attaches to the holder at `socket`, replaying every journaled line after `from_seq`.
    pub async fn attach(
        socket: &Path,
        from_seq: u64,
    ) -> Result<(Self, mpsc::UnboundedReceiver<AcpEvent>, HoldHello), AcpError> {
        Self::attach_within(socket, from_seq, HELLO_TIMEOUT).await
    }

    /// [`attach`](Self::attach) with its own limit on connecting, greeting and the hello.
    #[doc(hidden)]
    pub async fn attach_within(
        socket: &Path,
        from_seq: u64,
        limit: Duration,
    ) -> Result<(Self, mpsc::UnboundedReceiver<AcpEvent>, HoldHello), AcpError> {
        if from_seq == u64::MAX {
            return Err(AcpError::Protocol(
                "attach from_seq u64::MAX is reserved".to_owned(),
            ));
        }

        let handshake = async {
            let stream = UnixStream::connect(socket).await?;
            let (read, mut write) = stream.into_split();
            let mut reader = BufReader::new(read);
            let greeting = json!({"dune_hold": "attach", "v": HOLD_PROTOCOL, "from": from_seq});

            write.write_all(format!("{greeting}\n").as_bytes()).await?;

            let hello = dispatch::read_hello(&mut reader).await?;

            Ok::<_, AcpError>((reader, write, hello))
        };

        let (reader, write, hello) = tokio::time::timeout(limit, handshake)
            .await
            .map_err(|_| AcpError::Timeout(limit))??;

        let (inner, outbox) = Inner::new(from_seq);
        let (events, receiver) = mpsc::unbounded_channel();

        tokio::spawn(rpc::write_loop(Arc::downgrade(&inner), outbox, write));
        tokio::spawn(dispatch::pump(Arc::downgrade(&inner), events, reader));

        Ok((Self { inner }, receiver, hello))
    }

    /// Sends a request; the receiver resolves with the `result` or the error.
    pub fn request(&self, method: &str, params: Value) -> Reply {
        self.inner.request(method, params)
    }

    pub fn notify(&self, method: &str, params: Value) {
        self.inner
            .send(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    /// Answers a request the agent made (a permission prompt).
    pub fn respond(&self, id: Value, result: Value) {
        self.inner
            .send(&json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }

    /// Asks the holder to stop the agent.
    pub fn kill(&self) {
        self.inner.send(&json!({"dune_hold": "kill"}));
    }

    /// The holder seq of the last line read. It runs ahead of what the consumer has handled, so
    /// persist the seq of [`AcpEvent::Seq`] (after folding the line's events), not this one.
    pub fn seq(&self) -> u64 {
        self.inner.seq.load(Ordering::Relaxed)
    }
}
