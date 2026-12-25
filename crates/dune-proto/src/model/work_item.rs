use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What sort of work an item tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkItemKind {
    Feature,
    Task,
    Bug,
    Finding,
    Chore,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// Where a work item stands in its lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum WorkItemState {
    Backlog,
    Ready,
    InProgress,
    Review,
    Done,
    Blocked,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// A unit of tracked work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorkItem {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub kind: WorkItemKind,
    pub state: WorkItemState,
    pub priority: u8,
    pub severity: Option<String>,
    pub creator: String,
    pub assignee: Option<String>,
    pub team_id: Option<String>,
    pub depends_on: Vec<String>,
    pub thread_id: Option<String>,
}
