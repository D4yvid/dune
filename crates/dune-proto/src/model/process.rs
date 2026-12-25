use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a registered process does for dune.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ProcessRole {
    Serve,
    Hold,
    Agent,
    AcpAdapter,
    Mcp,
    TaskRun,
    Index,
    Ingest,
    Relay,
    Child,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// Which processes `process.list` returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ProcessView {
    Live,
    History,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// A process and the children dune knows under it; times are unix
/// milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProcessInfo {
    pub pid: u32,
    pub start_time: u64,
    pub role: ProcessRole,
    pub unix_user: String,
    pub parent: Option<u32>,
    pub session_id: Option<String>,
    pub project_id: Option<String>,
    pub command: String,
    pub started_at: u64,
    pub exited_at: Option<u64>,
    pub exit_status: Option<i32>,
    pub children: Vec<ProcessInfo>,
}

/// What a usage subscription or history covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UsageScope {
    Total,
    Project,
    Agent,
    Session,
    Process,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// One resource reading.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsageNumbers {
    pub cpu_percent: f64,
    pub rss_bytes: u64,
    pub read_bytes_per_sec: Option<u64>,
    pub write_bytes_per_sec: Option<u64>,
    pub open_files: Option<u32>,
}

/// One process in a usage sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ProcessUsage {
    pub pid: u32,
    pub role: ProcessRole,
    pub session_id: Option<String>,
    pub uptime_secs: u64,
    pub usage: UsageNumbers,
}

/// One minute of stored usage; `minute` counts minutes since the unix epoch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct UsagePoint {
    pub minute: u64,
    pub cpu_avg: f64,
    pub rss_avg: u64,
    pub rss_max: u64,
    pub read_bytes: Option<u64>,
    pub write_bytes: Option<u64>,
}
