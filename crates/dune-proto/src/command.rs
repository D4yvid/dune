use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A client request, tagged by `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind")]
#[ts(export)]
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
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// A command with the id the reply will echo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CommandFrame {
    pub id: String,
    pub command: Command,
}
