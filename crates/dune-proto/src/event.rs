use serde::Serialize;
use ts_rs::TS;

use crate::error::ErrorData;
use crate::model::channel::Message;
use crate::model::engine::EngineInfo;
use crate::model::inbox::InboxItem;
use crate::model::init::InitRun;
use crate::model::machine::Machine;
use crate::model::process::{ProcessUsage, UsageNumbers};
use crate::model::session::{EngineKind, Session};
use crate::model::team::Agent;
use crate::model::transcript::SessionItem;
use crate::model::work_item::WorkItem;
use crate::reply::ResultData;

/// A server event, tagged by `type` with its payload under `data`.
///
/// Decoding is lenient: any unknown `type` becomes [`Event::Unknown`].
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", content = "data")]
pub enum Event {
    #[serde(rename = "result")]
    Result(ResultData),
    #[serde(rename = "error")]
    Error(ErrorData),
    #[serde(rename = "resync")]
    Resync { head_seq: u64 },
    #[serde(rename = "message.posted")]
    MessagePosted(Message),
    #[serde(rename = "message.seen")]
    MessageSeen { message_id: String, agent: String },
    #[serde(rename = "agent.updated")]
    AgentUpdated(Agent),
    #[serde(rename = "inbox.updated")]
    InboxUpdated { items: Vec<InboxItem> },
    #[serde(rename = "work_item.updated")]
    WorkItemUpdated(WorkItem),
    #[serde(rename = "machine.updated")]
    MachineUpdated(Machine),
    #[serde(rename = "session.updated")]
    SessionUpdated(Session),
    /// The item at `index` of a session transcript; an existing index
    /// replaces the item.
    #[serde(rename = "session.item")]
    SessionItem {
        session_id: String,
        index: u32,
        item: SessionItem,
    },
    #[serde(rename = "session.deleted")]
    SessionDeleted { session_id: String },
    #[serde(rename = "engine.updated")]
    EngineUpdated(EngineInfo),
    /// `skipped` counts the lines dropped since the previous progress event.
    #[serde(rename = "engine.progress")]
    EngineProgress {
        engine: EngineKind,
        line: String,
        skipped: u32,
    },
    /// A usage reading for the subscribing connection only; never replayed.
    #[serde(rename = "usage.sample")]
    UsageSample {
        subscription_id: String,
        at: u64,
        total: UsageNumbers,
        processes: Vec<ProcessUsage>,
    },
    /// A `/init` run changed phase or specialist.
    #[serde(rename = "init.updated")]
    InitUpdated { run: InitRun },
    /// Decode-only sentinel for an event type this build does not know; never
    /// sent on purpose (it serializes as `{"type":"unknown"}`).
    #[serde(rename = "unknown")]
    #[ts(skip)]
    Unknown,
}

mod decode;
