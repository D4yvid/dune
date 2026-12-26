//! Server configuration and its defaults.

use std::net::SocketAddr;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use dune_launcher::engines::{DEFAULT_NIXPKGS, PROFILES_ROOT, profile_in};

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
    /// The services around the agents: the MCP socket and the paths agents need.
    pub services: ServiceConfig,
}

/// The default agent user the launcher runs agents as.
pub const DEFAULT_AGENT_USER: &str = "dune-agent";
/// The most concurrent connections the MCP socket serves.
pub const MCP_MAX_CONNECTIONS: usize = 64;
/// How long a new MCP connection gets to present its token.
pub const MCP_HANDSHAKE: Duration = Duration::from_secs(10);

/// Settings of the services around the agents. Later tasks add fields here only.
#[derive(Debug, Clone)]
pub struct ServiceConfig {
    /// The MCP socket; `None` is `mcp.sock` in the data directory.
    pub mcp_socket: Option<PathBuf>,
    /// The dune binary agents run as `dune mcp`.
    pub dune_bin: PathBuf,
    /// The user agents run as (their paths derive from it).
    pub agent_user: String,
    /// The most concurrent MCP connections; one more is answered `busy`.
    pub mcp_max_connections: usize,
    /// How long an MCP connection gets to send its token line.
    pub mcp_handshake: Duration,
    /// Serve refuses to start when the MCP socket cannot open (set with the launcher, where
    /// agents are sandboxed and need it); otherwise the failure is logged.
    pub mcp_required: bool,
    /// Where Nix keeps its profiles; the agent's profile under it lists the installed engines.
    pub profiles_root: PathBuf,
    /// The nixpkgs revision of every Nix command (`github:NixOS/nixpkgs/<40 hex digits>`).
    pub nixpkgs: String,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            mcp_socket: None,
            dune_bin: std::env::current_exe().unwrap_or_else(|_| "dune".into()),
            agent_user: DEFAULT_AGENT_USER.to_owned(),
            mcp_max_connections: MCP_MAX_CONNECTIONS,
            mcp_handshake: MCP_HANDSHAKE,
            mcp_required: false,
            profiles_root: PathBuf::from(PROFILES_ROOT),
            nixpkgs: DEFAULT_NIXPKGS.to_owned(),
        }
    }
}

impl ServiceConfig {
    /// The agent user's Nix profile: `<profiles_root>/per-user/<agent_user>/profile`.
    #[must_use]
    pub fn agent_profile(&self) -> PathBuf {
        profile_in(&self.profiles_root, &self.agent_user)
    }

    /// The MCP socket path: the configured one, else `mcp.sock` in `data_dir`.
    #[must_use]
    pub fn socket_path(&self, data_dir: &Path) -> PathBuf {
        self.mcp_socket
            .clone()
            .unwrap_or_else(|| data_dir.join("mcp.sock"))
    }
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
