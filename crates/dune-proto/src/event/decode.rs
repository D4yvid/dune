//! Lenient decoding of [`Event`]: an unknown `type` becomes [`Event::Unknown`].

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::Event;
use crate::model::inbox::InboxItem;
use crate::model::init::InitRun;
use crate::model::process::{ProcessUsage, UsageNumbers};
use crate::model::session::EngineKind;
use crate::model::transcript::SessionItem;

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

#[derive(Deserialize)]
struct DeletedData {
    session_id: String,
}

#[derive(Deserialize)]
struct ProgressData {
    engine: EngineKind,
    line: String,
    skipped: u32,
}

#[derive(Deserialize)]
struct InitData {
    run: InitRun,
}

#[derive(Deserialize)]
struct SampleData {
    subscription_id: String,
    at: u64,
    total: UsageNumbers,
    processes: Vec<ProcessUsage>,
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
            _ => new_event(&raw.kind, raw.data),
        }
    }
}

fn new_event<E: serde::de::Error>(kind: &str, data: Value) -> Result<Event, E> {
    match kind {
        "session.deleted" => payload(data).map(|d: DeletedData| Event::SessionDeleted {
            session_id: d.session_id,
        }),
        "engine.updated" => payload(data).map(Event::EngineUpdated),
        "engine.progress" => payload(data).map(|d: ProgressData| Event::EngineProgress {
            engine: d.engine,
            line: d.line,
            skipped: d.skipped,
        }),
        "usage.sample" => payload(data).map(|d: SampleData| Event::UsageSample {
            subscription_id: d.subscription_id,
            at: d.at,
            total: d.total,
            processes: d.processes,
        }),
        "init.updated" => payload(data).map(|d: InitData| Event::InitUpdated { run: d.run }),
        _ => Ok(Event::Unknown),
    }
}
