use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Why an item is waiting for the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum InboxKind {
    Plan,
    Deploy,
    Merge,
    Question,
    Permission,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// Something that needs the owner; the decision happens in the thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InboxItem {
    pub id: String,
    pub project_id: String,
    pub kind: InboxKind,
    pub title: String,
    pub summary: String,
    pub thread_id: String,
    pub message_id: String,
    pub created_at: u64,
}
