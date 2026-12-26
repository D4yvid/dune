use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::channel::ToolStatus;

/// What a tool call does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Execute,
    Think,
    Fetch,
    Other,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// A file change made by a tool call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Diff {
    pub path: String,
    pub old_text: Option<String>,
    pub new_text: String,
}

/// Progress of one plan step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    Pending,
    Running,
    Done,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// One step of an agent plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlanStep {
    pub content: String,
    pub status: PlanStatus,
}

/// A choice offered by a permission request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PermissionOption {
    pub id: String,
    pub name: String,
    pub kind: String,
}

/// One entry of a session transcript, tagged by `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SessionItem {
    User {
        text: String,
        at: u64,
        pending: bool,
        /// A queued prompt that was never sent: its session was closed first. Absent in older
        /// messages, which means `false`.
        #[serde(default)]
        dropped: bool,
    },
    Agent {
        text: String,
    },
    Thought {
        text: String,
    },
    Tool {
        id: String,
        title: String,
        tool_kind: ToolKind,
        status: ToolStatus,
        command: Option<String>,
        output: Option<String>,
        diffs: Vec<Diff>,
    },
    Plan {
        steps: Vec<PlanStep>,
    },
    Permission {
        request_id: String,
        title: String,
        options: Vec<PermissionOption>,
        answer: Option<String>,
        /// The request can no longer be answered: the agent's connection ended first. Absent in
        /// older messages, which means `false`.
        #[serde(default)]
        expired: bool,
    },
    Error {
        text: String,
    },
    TurnEnd {
        stop_reason: String,
        secs: u32,
    },
    Compaction {
        done: bool,
    },
    /// Something the owner should know about the session that is neither the agent's nor an
    /// error, such as a worktree's checkout warnings. Older clients decode it as `Unknown`.
    Notice {
        text: String,
    },
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}
