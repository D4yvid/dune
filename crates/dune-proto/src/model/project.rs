use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A project as listed in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub pending_for_owner: u32,
    pub agents_working: u32,
}
