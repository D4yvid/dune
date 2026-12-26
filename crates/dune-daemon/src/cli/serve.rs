//! Arguments of `dune serve` and their conversion to the server configuration.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use clap::Args;
use clap::builder::BoolishValueParser;

use super::limits::{self, LimitArgs};
use super::{clean_origins, resolve_data_dir, spawner};
use dune_launcher::engines::{DEFAULT_NIXPKGS, check_nixpkgs};

use crate::config::{DEFAULT_AGENT_USER, DEFAULT_LISTEN, ServerConfig, ServiceConfig};
use crate::owner_env;

/// Where the launcher's MCP directory puts the socket.
const LAUNCHER_MCP_SOCKET: &str = "/run/dune-mcp/mcp.sock";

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
    /// The MCP socket agents call back through (default `/run/dune-mcp/mcp.sock` with the
    /// launcher, else `mcp.sock` in the data directory).
    #[arg(long, env = "DUNE_MCP_SOCKET")]
    pub mcp_socket: Option<PathBuf>,
    /// The dune binary agents run as `dune mcp` (default: this one).
    #[arg(long, env = "DUNE_BIN")]
    pub dune_bin: Option<PathBuf>,
    /// The user agents run as; their paths derive from it.
    #[arg(long, env = "DUNE_AGENT_USER", default_value = DEFAULT_AGENT_USER)]
    pub agent_user: String,
    /// The nixpkgs revision of every Nix command, `github:NixOS/nixpkgs/<40 hex digits>`.
    #[arg(long, env = "DUNE_NIXPKGS", default_value = DEFAULT_NIXPKGS)]
    pub nixpkgs: String,
    #[command(flatten)]
    pub limits: LimitArgs,
}

impl ServeArgs {
    /// Resolves the data directory and the spawner and builds the server configuration.
    pub fn into_config(self) -> anyhow::Result<ServerConfig> {
        check_nixpkgs(&self.nixpkgs).map_err(|error| anyhow::anyhow!(error.0))?;

        let data_dir = resolve_data_dir(self.data_dir)?;
        let dune_bin = match self.dune_bin {
            Some(path) => path,
            None => std::env::current_exe().context("cannot find the dune binary")?,
        };
        let mcp_required = self.launcher.is_some();
        let mcp_socket = self.mcp_socket.or_else(|| {
            self.launcher
                .is_some()
                .then(|| PathBuf::from(LAUNCHER_MCP_SOCKET))
        });
        let spawner = spawner::select(
            self.launcher,
            self.unsandboxed_agents,
            self.projects_root,
            &data_dir,
            &dune_bin,
            &self.nixpkgs,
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
            services: ServiceConfig {
                mcp_socket,
                dune_bin,
                agent_user: self.agent_user,
                mcp_required,
                nixpkgs: self.nixpkgs,
                ..ServiceConfig::default()
            },
        })
    }
}
