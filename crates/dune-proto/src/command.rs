use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::process::{ProcessView, UsageScope};
use crate::model::session::{EngineKind, WorkMode};

/// A client request, tagged by `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind")]
pub enum Command {
    #[serde(rename = "device.list")]
    DeviceList,
    #[serde(rename = "device.revoke")]
    DeviceRevoke { device_id: String },
    #[serde(rename = "ping")]
    Ping,
    #[serde(rename = "project.list")]
    ProjectList,
    #[serde(rename = "team.list")]
    TeamList { project_id: String },
    #[serde(rename = "thread.list")]
    ThreadList { project_id: String },
    #[serde(rename = "thread.messages")]
    ThreadMessages {
        thread_id: String,
        before: Option<String>,
        limit: u32,
    },
    #[serde(rename = "inbox.list")]
    InboxList,
    #[serde(rename = "work_item.list")]
    WorkItemList { project_id: String },
    #[serde(rename = "machine.list")]
    MachineList,
    #[serde(rename = "project.create")]
    ProjectCreate {
        name: String,
        #[serde(default)]
        #[ts(optional = nullable)]
        init_profile_id: Option<String>,
    },
    #[serde(rename = "project.import")]
    ProjectImport {
        name: String,
        path: Option<String>,
        url: Option<String>,
        #[serde(default)]
        #[ts(optional = nullable)]
        init_profile_id: Option<String>,
    },
    #[serde(rename = "project.init")]
    ProjectInit {
        project_id: String,
        profile_id: String,
        /// A profile per role (`designer`, `security`, ...) in place of `profile_id`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional = nullable)]
        role_profiles: Option<BTreeMap<String, String>>,
    },
    #[serde(rename = "project.env.build")]
    ProjectEnvBuild { project_id: String },
    #[serde(rename = "engine.available")]
    EngineAvailable,
    #[serde(rename = "engine.install")]
    EngineInstall { engine: EngineKind },
    #[serde(rename = "engine.update")]
    EngineUpdate { engine: EngineKind },
    #[serde(rename = "engine.remove")]
    EngineRemove { engine: EngineKind },
    #[serde(rename = "process.list")]
    ProcessList { view: ProcessView },
    #[serde(rename = "usage.subscribe")]
    UsageSubscribe {
        scope: UsageScope,
        id: Option<String>,
        interval_ms: Option<u32>,
    },
    #[serde(rename = "usage.unsubscribe")]
    UsageUnsubscribe { subscription_id: String },
    #[serde(rename = "usage.history")]
    UsageHistory {
        scope: UsageScope,
        id: Option<String>,
        from: u64,
        to: u64,
    },
    #[serde(rename = "engine.profile.add")]
    EngineProfileAdd {
        name: String,
        engine: EngineKind,
        account: String,
        model: Option<String>,
        command: Option<Vec<String>>,
    },
    #[serde(rename = "engine.profile.list")]
    EngineProfileList,
    #[serde(rename = "session.start")]
    SessionStart {
        profile_id: String,
        project_id: Option<String>,
        title: Option<String>,
        prompt: Option<String>,
        #[serde(default)]
        #[ts(optional = nullable)]
        mode: Option<WorkMode>,
        #[serde(default)]
        #[ts(optional = nullable)]
        base: Option<String>,
    },
    #[serde(rename = "session.prompt")]
    SessionPrompt { session_id: String, text: String },
    #[serde(rename = "session.steer")]
    SessionSteer { session_id: String, text: String },
    #[serde(rename = "session.stop")]
    SessionStop { session_id: String },
    #[serde(rename = "session.close")]
    SessionClose { session_id: String },
    #[serde(rename = "session.delete")]
    SessionDelete { session_id: String },
    #[serde(rename = "session.merge")]
    SessionMerge { session_id: String },
    #[serde(rename = "session.switch_profile")]
    SessionSwitchProfile {
        session_id: String,
        profile_id: String,
    },
    #[serde(rename = "session.list")]
    SessionList { project_id: Option<String> },
    #[serde(rename = "session.transcript")]
    SessionTranscript {
        session_id: String,
        from: u32,
        limit: u32,
    },
    #[serde(rename = "permission.answer")]
    PermissionAnswer {
        session_id: String,
        request_id: String,
        option_id: String,
    },
    /// Decode-only sentinel for a kind this build does not know; never sent
    /// on purpose (it serializes as `{"kind":"unknown"}`).
    #[serde(other, rename = "unknown")]
    #[ts(skip)]
    Unknown,
}

/// A command with the id the reply will echo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CommandFrame {
    pub id: String,
    pub command: Command,
}
