//! Arguments of `dune serve` and their conversion to the server configuration.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use clap::Args;
use clap::builder::BoolishValueParser;

use super::limits::{self, LimitArgs};
use super::{clean_origins, resolve_data_dir, spawner};
use crate::config::{DEFAULT_LISTEN, ServerConfig};
use crate::owner_env;

#[derive(Debug, Args)]
pub struct ServeArgs {
    /// Address to listen on.
    #[arg(long, env = "DUNE_LISTEN", default_value = DEFAULT_LISTEN)]
    pub listen: SocketAddr,
    /// Data directory (defaults to `$DUNE_DATA_DIR`, then the platform data directory).
    #[arg(long, env = "DUNE_DATA_DIR")]
    pub data_dir: Option<PathBuf>,
    /// Serve fake data for frontend development.
    #[arg(long, env = "DUNE_FIXTURES", value_parser = BoolishValueParser::new())]
    pub fixtures: bool,
    /// Origin allowed to open the WebSocket; repeat for several.
    #[arg(
        long = "allowed-origin",
        env = "DUNE_ALLOWED_ORIGINS",
        value_delimiter = ','
    )]
    pub allowed_origins: Vec<String>,
    /// Send the device cookie without `Secure` (plain-HTTP testing only).
    #[arg(long, env = "DUNE_INSECURE_HTTP", value_parser = BoolishValueParser::new())]
    pub insecure_http: bool,
    /// Milliseconds between live events in fixtures mode.
    #[arg(
        long,
        env = "DUNE_FIXTURES_TICK_MS",
        default_value_t = 2000,
        hide = true,
        value_parser = limits::at_least_one_ms()
    )]
    pub fixtures_tick_ms: u64,
    /// The launcher socket that spawns sandboxed agents (set by `dune launcher`).
    #[arg(long, env = "DUNE_LAUNCHER")]
    pub launcher: Option<PathBuf>,
    /// Run agents as the daemon's own user, without a sandbox (development and tests only).
    #[arg(long, env = "DUNE_UNSANDBOXED_AGENTS", value_parser = BoolishValueParser::new())]
    pub unsandboxed_agents: bool,
    /// Where projects live (default `/work`, or `projects` in the data directory when unsandboxed).
    #[arg(long, env = "DUNE_PROJECTS_ROOT")]
    pub projects_root: Option<PathBuf>,
    #[command(flatten)]
    pub limits: LimitArgs,
}

impl ServeArgs {
    /// Resolves the data directory and the spawner and builds the server configuration.
    pub fn into_config(self) -> anyhow::Result<ServerConfig> {
        let data_dir = resolve_data_dir(self.data_dir)?;
        let spawner = spawner::select(
            self.launcher,
            self.unsandboxed_agents,
            self.projects_root,
            &data_dir,
        )?;

        Ok(ServerConfig {
            listen: self.listen,
            data_dir,
            fixtures: self.fixtures,
            allowed_origins: clean_origins(self.allowed_origins),
            insecure_http: self.insecure_http,
            fixtures_tick: Duration::from_millis(self.fixtures_tick_ms),
            owner_password: owner_env::from_env()?,
            limits: self.limits.into_limits()?,
            spawner,
            sessions: Default::default(),
        })
    }
}
