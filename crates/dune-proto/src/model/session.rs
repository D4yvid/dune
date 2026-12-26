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
    Antigravity,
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
    /// Waiting for an account's quota to reset.
    Sleeping,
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
    /// A non-error status detail, such as why a start is taking long. Absent when there is
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notice: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub mode: WorkMode,
    #[serde(default)]
    pub workdir: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub base: Option<String>,
    /// Unix ms at which a sleeping session wakes.
    #[serde(default)]
    pub sleep_until: Option<u64>,
}

/// Where a session works: the project folder itself or its own worktree.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum WorkMode {
    #[default]
    ProjectRoot,
    Worktree,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// The outcome of merging a worktree session back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MergeResult {
    pub commit: Option<String>,
    pub conflicts: Vec<String>,
    pub uncommitted: u32,
    /// What the owner should know about the merge (LFS files stay pointers). Absent when there
    /// is nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<String>>")]
    pub warnings: Vec<String>,
}
