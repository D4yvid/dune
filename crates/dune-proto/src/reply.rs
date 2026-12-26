use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::channel::{Message, Thread};
use crate::model::device::Device;
use crate::model::engine::EngineInfo;
use crate::model::inbox::InboxItem;
use crate::model::machine::Machine;
use crate::model::process::{ProcessInfo, UsagePoint};
use crate::model::project::Project;
use crate::model::session::{EngineProfile, MergeResult, Session};
use crate::model::team::{Agent, Team};
use crate::model::transcript::SessionItem;
use crate::model::work_item::WorkItem;

/// The successful answer to a command, tagged by `kind`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind")]
pub enum Reply {
    #[serde(rename = "device.list")]
    DeviceList { devices: Vec<Device> },
    #[serde(rename = "ok")]
    Ok,
    #[serde(rename = "pong")]
    Pong,
    #[serde(rename = "project.list")]
    ProjectList { projects: Vec<Project> },
    #[serde(rename = "team.list")]
    TeamList {
        teams: Vec<Team>,
        agents: Vec<Agent>,
    },
    #[serde(rename = "thread.list")]
    ThreadList { threads: Vec<Thread> },
    #[serde(rename = "thread.messages")]
    ThreadMessages {
        messages: Vec<Message>,
        has_more: bool,
    },
    #[serde(rename = "inbox.list")]
    InboxList { items: Vec<InboxItem> },
    #[serde(rename = "work_item.list")]
    WorkItemList { items: Vec<WorkItem> },
    #[serde(rename = "machine.list")]
    MachineList { machines: Vec<Machine> },
    #[serde(rename = "project")]
    Project { project: Project },
    #[serde(rename = "engine.profile")]
    EngineProfile { profile: EngineProfile },
    #[serde(rename = "engine.profile.list")]
    EngineProfileList { profiles: Vec<EngineProfile> },
    #[serde(rename = "session")]
    Session { session: Session },
    #[serde(rename = "session.list")]
    SessionList { sessions: Vec<Session> },
    #[serde(rename = "session.transcript")]
    SessionTranscript {
        items: Vec<SessionItem>,
        from: u32,
        total: u32,
    },
    #[serde(rename = "session.merged")]
    SessionMerged { result: MergeResult },
    #[serde(rename = "init")]
    Init {
        run_id: String,
        coordinator_session: String,
    },
    #[serde(rename = "project.env")]
    ProjectEnv { path: String },
    #[serde(rename = "engine.available")]
    EngineAvailable { engines: Vec<EngineInfo> },
    #[serde(rename = "engine")]
    Engine { engine: EngineInfo },
    #[serde(rename = "process.list")]
    ProcessList { processes: Vec<ProcessInfo> },
    #[serde(rename = "usage.subscribed")]
    UsageSubscribed { subscription_id: String },
    #[serde(rename = "usage.history")]
    UsageHistory { points: Vec<UsagePoint> },
    /// Decode-only sentinel for a kind this build does not know; never sent
    /// on purpose (it serializes as `{"kind":"unknown"}`).
    #[serde(other, rename = "unknown")]
    #[ts(skip)]
    Unknown,
}

/// Payload of a `result` event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ResultData {
    pub id: String,
    pub reply: Reply,
}
