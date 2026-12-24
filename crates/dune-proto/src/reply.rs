use serde::{Deserialize, Serialize};

use crate::model::device::Device;

/// The successful answer to a command, tagged by `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Reply {
    #[serde(rename = "device.list")]
    DeviceList { devices: Vec<Device> },
    #[serde(rename = "ok")]
    Ok,
    #[serde(rename = "pong")]
    Pong,
    #[serde(other)]
    Unknown,
}

/// Payload of a `result` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultData {
    pub id: String,
    pub reply: Reply,
}
