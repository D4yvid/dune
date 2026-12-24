use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Why an item is waiting for the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum InboxKind {
    Plan,
    Deploy,
    Merge,
    Question,
    Permission,
    /// A value this build does not know; render it generically.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// Something that needs the owner; the decision happens in the thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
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
