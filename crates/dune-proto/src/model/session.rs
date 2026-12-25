use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Which kind of agent engine a profile runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum EngineKind {
    ClaudeCode,
    Codex,
    /// Any command that speaks ACP over stdio.
    AcpCommand,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// A saved way to run an engine: its account, model and, for `acp-command`,
/// the command line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EngineProfile {
    pub id: String,
    pub name: String,
    pub engine: EngineKind,
    pub account: String,
    pub model: Option<String>,
    pub command: Option<Vec<String>>,
}

/// Where a session is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Starting,
    Idle,
    Working,
    WaitingOwner,
    Closed,
    Error,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// An agent session; times are unix milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Session {
    pub id: String,
    pub project_id: Option<String>,
    pub profile_id: String,
    pub engine: EngineKind,
    pub title: String,
    pub state: SessionState,
    pub error: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
}
