//! What a session task deals in: its commands, its seed, the results of work it started and the
//! state of its agent connection.

use dune_acp::client::{AcpClient, AcpError};
use dune_proto::Reply;
use dune_proto::model::session::EngineKind;
use dune_proto::model::transcript::SessionItem;
use dune_store::profiles::ProfileRow;
use dune_store::projects::ProjectRow;
use dune_store::sessions::SessionRow;
use serde_json::Value;
use tokio::sync::oneshot;
use tokio::time::Instant;

use super::connect::{Conn, ConnectError};
use crate::server::Failure;

/// Where a session command's answer goes.
pub(crate) type Answer = oneshot::Sender<Result<Reply, Failure>>;

/// A command for a session task.
pub(crate) enum Op {
    /// Brings the agent up if it is not, then sends `text` (a bare start has none).
    Prompt {
        text: Option<String>,
        reply: Answer,
    },
    Answer {
        request_id: String,
        option_id: String,
        reply: Answer,
    },
    Close {
        reply: Answer,
    },
    Transcript {
        from: u32,
        limit: u32,
        reply: Answer,
    },
}

/// What a session task starts from.
pub(crate) struct Seed {
    pub row: SessionRow,
    pub profile: ProfileRow,
    pub engine: EngineKind,
    pub project: Option<ProjectRow>,
    pub items: Vec<SessionItem>,
}

/// Results of work the task started, tagged with the connection generation they belong to (moe
/// ADR 0033): one from an older connection is ignored.
pub(super) enum Inner {
    Connected {
        generation: u64,
        result: Result<Conn, ConnectError>,
    },
    TurnDone {
        generation: u64,
        result: Result<Value, AcpError>,
    },
}

pub(super) enum Link {
    Down,
    Connecting,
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
    pub deadline: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flow {
    Stay,
    Exit,
}
