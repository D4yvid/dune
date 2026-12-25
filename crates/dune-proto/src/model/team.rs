use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A team of agents inside a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Team {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub icon: String,
    pub lead: String,
    pub members: Vec<String>,
}

/// What an agent is doing right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    Idle,
    Working,
    WaitingOwner,
    Error,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// An agent that belongs to a team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Agent {
    pub name: String,
    pub team_id: String,
    pub role: String,
    pub engine: String,
    pub model: String,
    pub status: AgentStatus,
    pub activity: Option<String>,
    pub machine: Option<String>,
    pub picture: Option<String>,
    pub memory_lessons: u32,
}
