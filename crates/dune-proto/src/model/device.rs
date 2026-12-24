use serde::{Deserialize, Serialize};

/// A paired device that may open a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub last_seen: Option<u64>,
}
