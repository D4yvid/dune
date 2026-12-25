// Adapted from moe (crates/moe-acp/src/lib.rs), AGPL-3.0-only.
//! Async ACP client attached to a session holder: JSON-RPC over the holder's Unix socket.
//!
//! Dropping the client closes its connection; the holder keeps the agent running. Use
//! [`AcpClient::kill`] to stop the agent.

mod dispatch;
mod rpc;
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

/// How long a holder gets to answer the attach with its hello.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, thiserror::Error)]
pub enum AcpError {
    #[error("holder socket: {0}")]
    Socket(#[from] io::Error),
    #[error("agent exited")]
    Exited,
    #[error("the agent did not answer within {0} s")]
    Timeout(u64),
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
    /// The holder seq of the last line handled, after the events of that line.
    Seq(u64),
    /// The agent or the connection ended; the text is the stderr tail.
    Exited(String),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct HoldHello {
    pub v: u32,
    pub oldest: u64,
    pub last: u64,
}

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
        if from_seq == u64::MAX {
            return Err(AcpError::Protocol(
                "attach from_seq u64::MAX is reserved".to_owned(),
            ));
        }

        let stream = UnixStream::connect(socket).await?;
        let (read, mut write) = stream.into_split();
        let mut reader = BufReader::new(read);
        let greeting = json!({"dune_hold": "attach", "v": HOLD_PROTOCOL, "from": from_seq});

        write.write_all(format!("{greeting}\n").as_bytes()).await?;

        let hello = tokio::time::timeout(HELLO_TIMEOUT, dispatch::read_hello(&mut reader))
            .await
            .map_err(|_| AcpError::Timeout(HELLO_TIMEOUT.as_secs()))??;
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

    /// The holder seq of the last line handled; persist it and attach from it next time.
    pub fn seq(&self) -> u64 {
        self.inner.seq.load(Ordering::Relaxed)
    }
}
