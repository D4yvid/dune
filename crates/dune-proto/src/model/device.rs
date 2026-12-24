use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A paired device that may open a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub last_seen: Option<u64>,
}
