use serde::{Deserialize, Serialize};

/// A client request, tagged by `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Command {
    #[serde(rename = "device.list")]
    DeviceList,
    #[serde(rename = "device.revoke")]
    DeviceRevoke { device_id: String },
    #[serde(rename = "ping")]
    Ping,
    #[serde(other)]
    Unknown,
}

/// A command with the id the reply will echo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandFrame {
    pub id: String,
    pub command: Command,
}
