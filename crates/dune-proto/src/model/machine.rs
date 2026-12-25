use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How a machine is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MachineKind {
    /// A machine running the dune node agent.
    Node,
    /// A machine reached over SSH.
    Ssh,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// Resource usage, each value a percentage.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
pub struct MachineUsage {
    pub cpu_pct: f32,
    pub mem_pct: f32,
    pub disk_pct: f32,
}

/// A machine agents can run on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Machine {
    pub id: String,
    pub name: String,
    pub kind: MachineKind,
    pub online: bool,
    pub version: Option<String>,
    pub usage: Option<MachineUsage>,
    pub used_by: Vec<String>,
}
