use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where a `/init` run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum InitPhase {
    Coordinating,
    Specialists,
    Finishing,
    Done,
    Failed,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// Where one specialist of a run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SpecialistState {
    Running,
    Done,
    Failed,
    /// Its branch is merged into the coordinator's.
    Merged,
    /// Its branch could not be merged and is kept; the note says why.
    Conflict,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// One specialist session of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Specialist {
    pub role: String,
    /// Empty until the session has started.
    pub session_id: String,
    pub state: SpecialistState,
    /// Why the coordinator chose the role, or what went wrong.
    #[serde(default)]
    pub note: String,
}

/// A run of `/init`; times are unix milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InitRun {
    pub id: String,
    pub project_id: String,
    pub coordinator_session: String,
    pub phase: InitPhase,
    pub specialists: Vec<Specialist>,
    /// What the owner should know about the run: roles dropped, a fallback to the default list,
    /// why it failed. Empty when there is nothing.
    #[serde(default)]
    pub note: String,
    pub created_at: u64,
    pub updated_at: u64,
}
