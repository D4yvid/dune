use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a thread is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ThreadKind {
    Feature,
    WorkItem,
    Direct,
    /// A value this build does not know; render it generically.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// A conversation inside a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Thread {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub kind: ThreadKind,
    pub parent: Option<String>,
    pub participants: Vec<String>,
}

/// Progress of a tool call shown in a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ToolStatus {
    Running,
    Done,
    Failed,
    /// A value this build does not know; render it generically.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// One piece of message content, tagged by `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum MessagePart {
    Text {
        text: String,
    },
    Mention {
        agent: String,
    },
    TeamMention {
        team: String,
    },
    ToolCall {
        name: String,
        summary: String,
        status: ToolStatus,
    },
    Approval {
        title: String,
        summary: String,
        doc: Option<String>,
    },
    /// A value this build does not know; render it generically.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// A message in a thread; `at` is unix milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Message {
    pub id: String,
    pub thread_id: String,
    pub author: String,
    pub at: u64,
    pub parts: Vec<MessagePart>,
    pub seen_by: Vec<String>,
}
