use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WorkItemKind {
    Feature,
    Task,
    Bug,
    Finding,
    Chore,
    /// A value this build does not know; render it generically.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WorkItemState {
    Backlog,
    Ready,
    InProgress,
    Review,
    Done,
    Blocked,
    /// A value this build does not know; render it generically.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// A unit of tracked work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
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
