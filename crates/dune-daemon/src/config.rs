//! Server configuration and its defaults.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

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
