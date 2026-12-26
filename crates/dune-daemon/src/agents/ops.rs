//! What a session task deals in: its commands, its seed, the results of work it started and the
//! state of its agent connection.

use dune_acp::client::{AcpClient, AcpError, AcpEvent, HoldHello};
use dune_proto::Reply;
use dune_proto::model::session::EngineKind;
use dune_proto::model::transcript::SessionItem;
use dune_store::profiles::ProfileRow;
use dune_store::projects::ProjectRow;
use dune_store::sessions::SessionRow;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::oneshot;
use tokio::time::Instant;

use super::connect::{Conn, ConnectError};
use crate::server::Failure;

/// Where a session command's answer goes.
pub(crate) type Answer = oneshot::Sender<Result<Reply, Failure>>;

/// A command for a session task.
pub(crate) enum Op {
    /// Brings the agent up if it is not, then sends `text` (a bare start has none).
    Prompt { text: Option<String>, reply: Answer },
    /// Joins the running turn, or queues `text` when no turn runs or the agent refuses.
    Steer { text: String, reply: Answer },
    /// Cancels the running turn; a no-op otherwise.
    Stop { reply: Answer },
    /// Saves what can be saved now (the server is stopping).
    Save { reply: Answer },
    Answer {
        request_id: String,
        option_id: String,
        reply: Answer,
    },
    /// Ends the session. A `join` (a delete's close) that finds a close running waits for it
    /// instead of being refused.
    Close { reply: Answer, join: bool },
    Transcript {
        from: u32,
        limit: u32,
        reply: Answer,
    },
    /// The session's account hit its usage limit: the session sleeps until `until` (unix ms),
    /// after its running turn.
    Sleep { until: u64 },
    /// The account's sleep is over.
    Wake,
}

/// What a session task starts from.
pub(crate) struct Seed {
    pub row: SessionRow,
    pub profile: ProfileRow,
    pub engine: EngineKind,
    pub project: Option<ProjectRow>,
    pub items: Vec<SessionItem>,
    /// The session's holder still listens (or the session is in a turn, which only an attach,
    /// or its failure, settles): the task re-attaches to it instead of waiting for a prompt to
    /// spawn a new one.
    pub live: bool,
    /// The live holder's agent still owes the harness rule.
    pub instruct: bool,
    /// A notice the session shows once its agent is up (a new worktree's checkout warnings).
    pub notice: Option<String>,
}

/// Results of work the task started, tagged with the connection generation they belong to (moe
/// ADR 0033): one from an older connection is ignored.
pub(super) enum Inner {
    /// The start of `generation` waits for the earlier start of the session to settle.
    Waiting { generation: u64 },
    Connected {
        generation: u64,
        result: Result<Conn, ConnectError>,
    },
    /// The prompt response of a turn. It counts while that turn runs, even when it came over a
    /// connection that was lost since; a turn ended without it ignores it.
    TurnDone {
        turn: u64,
        result: Result<Value, AcpError>,
    },
    /// The agent's answer to `_dune/steer` for the pending user item at `index`.
    Steered {
        index: usize,
        text: String,
        result: Result<Value, AcpError>,
    },
    /// The attach to a holder that was already running; `lost` when a live connection to it
    /// broke (else the daemon started).
    Reattached {
        generation: u64,
        lost: bool,
        result: Result<Reattach, AcpError>,
    },
}

/// An attach to a running holder.
pub(super) struct Reattach {
    pub client: AcpClient,
    pub events: UnboundedReceiver<AcpEvent>,
    pub hello: HoldHello,
}

/// The running turn.
pub(super) struct Turn {
    pub id: u64,
    pub started: Instant,
    /// Set by a stop: when the session ends the turn itself if the agent has not.
    pub cancel_by: Option<Instant>,
    /// The JSON-RPC id of its prompt; `None` for a turn an earlier run started.
    pub request: Option<u64>,
    /// The pending items of the steers sent during the turn.
    pub steers: Vec<usize>,
}

pub(super) enum Link {
    Down,
    /// A fresh start: a holder is being made (a close waits for it to settle).
    Connecting,
    /// An attach to a holder that already runs; it makes no holder and no folders.
    Reattaching,
    Up(Up),
}

pub(super) struct Up {
    pub client: AcpClient,
    pub acp_id: String,
    /// The harness rule still has to lead the next prompt (acp-command profiles only).
    pub instruct: bool,
}

/// A prompt, or a bare start, waiting for the agent to come up.
pub(super) struct Waiting {
    pub text: Option<String>,
    pub reply: Answer,
}

pub(super) struct Closing {
    pub reply: Answer,
    /// Closes that joined this one: they get the same answer.
    pub joined: Vec<Answer>,
    pub deadline: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flow {
    Stay,
    Exit,
}
