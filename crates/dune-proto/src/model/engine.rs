use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::session::EngineKind;

/// Where an engine's installation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum EngineState {
    Absent,
    Installing,
    Removing,
    Installed,
    Failed,
    /// No Nix: the engine is only detected, not managed.
    Manual,
    /// Decode-only sentinel for a value this build does not know; render it
    /// generically. Never sent on purpose.
    #[serde(other)]
    #[ts(skip)]
    Unknown,
}

/// An engine of the catalog and its installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EngineInfo {
    pub engine: EngineKind,
    pub name: String,
    /// The nixpkgs attribute.
    pub package: Option<String>,
    pub state: EngineState,
    pub version: Option<String>,
    pub message: Option<String>,
}
