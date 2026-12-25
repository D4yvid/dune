use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::error::ErrorData;
use crate::model::channel::Message;
use crate::model::inbox::InboxItem;
use crate::model::machine::Machine;
use crate::model::session::Session;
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
    /// Decode-only sentinel for an event type this build does not know; never
    /// sent on purpose (it serializes as `{"type":"unknown"}`).
    #[serde(rename = "unknown")]
    #[ts(skip)]
    Unknown,
}

#[derive(Deserialize)]
struct RawEvent {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    data: Value,
}

#[derive(Deserialize)]
struct ResyncData {
    head_seq: u64,
}

#[derive(Deserialize)]
struct SeenData {
    message_id: String,
    agent: String,
}

#[derive(Deserialize)]
struct InboxData {
    items: Vec<InboxItem>,
}

#[derive(Deserialize)]
struct SessionItemData {
    session_id: String,
    index: u32,
    item: SessionItem,
}

fn payload<T: DeserializeOwned, E: serde::de::Error>(data: Value) -> Result<T, E> {
    serde_json::from_value(data).map_err(E::custom)
}

impl<'de> Deserialize<'de> for Event {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawEvent::deserialize(deserializer)?;

        match raw.kind.as_str() {
            "result" => payload(raw.data).map(Event::Result),
            "error" => payload(raw.data).map(Event::Error),
            "resync" => payload(raw.data).map(|d: ResyncData| Event::Resync {
                head_seq: d.head_seq,
            }),
            "message.posted" => payload(raw.data).map(Event::MessagePosted),
            "message.seen" => payload(raw.data).map(|d: SeenData| Event::MessageSeen {
                message_id: d.message_id,
                agent: d.agent,
            }),
            "agent.updated" => payload(raw.data).map(Event::AgentUpdated),
            "inbox.updated" => {
                payload(raw.data).map(|d: InboxData| Event::InboxUpdated { items: d.items })
            }
            "work_item.updated" => payload(raw.data).map(Event::WorkItemUpdated),
            "machine.updated" => payload(raw.data).map(Event::MachineUpdated),
            "session.updated" => payload(raw.data).map(Event::SessionUpdated),
            "session.item" => payload(raw.data).map(|d: SessionItemData| Event::SessionItem {
                session_id: d.session_id,
                index: d.index,
                item: d.item,
            }),
            _ => Ok(Event::Unknown),
        }
    }
}
