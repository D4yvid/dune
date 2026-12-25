//! Server configuration and its defaults.

use std::net::SocketAddr;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::agents::{SessionTimings, Spawner};
use crate::limits::Limits;

/// Default listen address: loopback only.
pub const DEFAULT_LISTEN: &str = "127.0.0.1:7420";

/// Everything `dune serve` needs to start.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub listen: SocketAddr,
    pub data_dir: PathBuf,
    pub fixtures: bool,
    /// Origins allowed to open the WebSocket. Requests without an `Origin`
    /// header (non-browser clients) are not affected.
    pub allowed_origins: Vec<String>,
    /// Drops the `Secure` cookie attribute, for plain-HTTP testing only.
    pub insecure_http: bool,
    /// Time between live events in fixtures mode.
    pub fixtures_tick: Duration,
    /// Owner password from the environment; applied at start when it differs.
    pub owner_password: Option<String>,
    /// Rate limits and the trusted proxies they read client addresses from.
    pub limits: Limits,
    /// How agents start and project folders are made; `None` runs without agents.
    pub spawner: Option<Arc<dyn Spawner>>,
    /// How long session tasks wait for things.
    pub sessions: SessionTimings,
}

/// The platform data directory for dune, if the home directory is known.
#[must_use]
pub fn default_data_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "dune").map(|dirs| dirs.data_dir().to_owned())
}

/// The database file inside a data directory.
#[must_use]
pub fn database_path(data_dir: &Path) -> PathBuf {
    data_dir.join("dune.db")
}

/// Creates the data directory (and missing parents) accessible by its owner
/// only. An existing directory keeps its mode.
pub fn create_data_dir(data_dir: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(data_dir)
}
