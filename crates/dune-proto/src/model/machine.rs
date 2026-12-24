use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MachineKind {
    Node,
    Ssh,
    /// A value this build does not know; render it generically.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// Resource usage, each value a percentage.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MachineUsage {
    pub cpu_pct: f32,
    pub mem_pct: f32,
    pub disk_pct: f32,
}

/// A machine agents can run on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Machine {
    pub id: String,
    pub name: String,
    pub kind: MachineKind,
    pub online: bool,
    pub version: Option<String>,
    pub usage: Option<MachineUsage>,
    pub used_by: Vec<String>,
}
