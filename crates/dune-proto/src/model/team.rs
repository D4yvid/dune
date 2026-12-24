use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A team of agents inside a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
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
#[ts(export)]
pub enum AgentStatus {
    Idle,
    Working,
    WaitingOwner,
    Error,
    /// A value this build does not know; render it generically.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// An agent that belongs to a team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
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
