//! `dune launcher`: the root launcher (see `dune_launcher`), and `dune launcher-ping`, a hidden
//! check that the launcher socket answers the serve user.

use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::Context;
use clap::Args;
use dune_launcher::LauncherConfig;
use dune_launcher::engines::DEFAULT_NIXPKGS;
use dune_launcher::envs::ENVS_DIR;
use dune_launcher::protocol::{Reply, Request};

const DEFAULT_SOCKET: &str = "/run/dune/launcher.sock";
const DEFAULT_MCP_DIR: &str = "/run/dune-mcp";

#[derive(Debug, Args)]
pub struct LauncherArgs {
    /// The user `dune serve` runs as; the only user allowed on the socket.
    #[arg(long, default_value = "dune")]
    serve_user: String,
    /// The user holders and agents run as.
    #[arg(long, default_value = "dune-agent")]
    agent_user: String,
    /// The launcher socket (its folder is made `root:<serve group>` 0750).
    #[arg(long, default_value = DEFAULT_SOCKET)]
    socket: PathBuf,
    /// Projects live directly inside this folder.
    #[arg(long, env = "DUNE_PROJECTS_ROOT", default_value = DEFAULT_PROJECTS_ROOT)]
    projects_root: PathBuf,
    /// The agent user's home.
    #[arg(long, default_value = "/home/dune-agent")]
    agent_home: PathBuf,
    /// The dune binary for holders and `dune` engine commands (defaults to this binary).
    #[arg(long, env = "DUNE_BIN")]
    dune_bin: Option<PathBuf>,
    /// The folder of the daemon's MCP socket: serve owns it, agents see it read-only.
    #[arg(long, env = "DUNE_MCP_DIR", default_value = DEFAULT_MCP_DIR)]
    mcp_dir: PathBuf,
    /// The nixpkgs revision of every Nix command, `github:NixOS/nixpkgs/<40 hex digits>`.
    #[arg(long, env = "DUNE_NIXPKGS", default_value = DEFAULT_NIXPKGS)]
    nixpkgs: String,
    /// Where the links to the projects' built package sets live (a GC root folder, only root
    /// writes there).
    #[arg(long, env = "DUNE_ENVS_DIR", default_value = ENVS_DIR)]
    envs_dir: PathBuf,
    /// Serve's data directory, also its `HOME`.
    #[arg(long, env = "DUNE_DATA_DIR")]
    data_dir: Option<PathBuf>,
    /// Arguments for `dune serve`, after `--`.
    #[arg(last = true)]
    serve_args: Vec<OsString>,
}

#[derive(Debug, Args)]
pub struct PingArgs {
    /// The launcher socket.
    #[arg(long, default_value = DEFAULT_SOCKET)]
    socket: PathBuf,
    /// The folder to import.
    #[arg(long, default_value = "/work/.dune-smoke")]
    path: PathBuf,
    /// Send this request line instead of the import.
    #[arg(long)]
    request: Option<String>,
}

/// Where the launcher keeps projects unless told otherwise; `serve` assumes it in launcher mode.
pub const DEFAULT_PROJECTS_ROOT: &str = "/work";

pub async fn execute(args: LauncherArgs) -> anyhow::Result<()> {
    let dune_bin = match args.dune_bin {
        Some(path) => path,
        None => std::env::current_exe().context("cannot find the dune binary; pass --dune-bin")?,
    };

    let config = LauncherConfig {
        serve_user: args.serve_user,
        agent_user: args.agent_user,
        socket: args.socket,
        projects_root: args.projects_root,
        agent_home: args.agent_home,
        dune_bin,
        mcp_dir: args.mcp_dir,
        nixpkgs: args.nixpkgs,
        envs_dir: args.envs_dir,
        data_dir: args.data_dir,
        serve_args: args.serve_args,
    };

    dune_launcher::run(config).await?;

    Ok(())
}

/// Prints the reply line; fails when it is an error.
pub async fn ping(args: PingArgs) -> anyhow::Result<()> {
    let request = match args.request {
        Some(line) => dune_launcher::protocol::decode_request(&line)
            .map_err(|reply| anyhow::anyhow!("bad --request: {}", reply.to_line()))?,
        None => Request::ImportProject { path: args.path },
    };

    let reply = dune_launcher::client::send(&args.socket, &request)
        .await
        .with_context(|| format!("cannot reach the launcher at {}", args.socket.display()))?;

    println!("{}", reply.to_line());

    if let Reply::Error { message, .. } = reply {
        anyhow::bail!("the launcher refused: {message}");
    }

    Ok(())
}
