//! Command-line interface of the `dune` binary.

mod acp;
mod hold;
mod launcher;
mod limits;

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use clap::builder::BoolishValueParser;
use clap::{Args, Parser, Subcommand};
use dune_store::{Store, StoreError, owner};

use crate::agents::{DirectSpawner, LauncherSpawner, Spawner};
use crate::auth;
use crate::config::{
    DEFAULT_LISTEN, ServerConfig, create_data_dir, database_path, default_data_dir,
};
use crate::hub::now_ms;
use crate::owner_env;
use crate::server;
use limits::LimitArgs;

#[derive(Debug, Parser)]
#[command(name = "dune", version, about = "The dune daemon")]
pub struct Cli {
    #[command(subcommand)]
    pub command: CliCommand,
}

#[derive(Debug, Subcommand)]
pub enum CliCommand {
    /// Run the HTTP and WebSocket server.
    Serve(ServeArgs),
    /// Own one agent session: keep its process and journal its output (spawned detached).
    Hold(hold::HoldArgs),
    /// Speak ACP on stdio for an engine (`claude`, `codex` or `fake`).
    Acp(acp::AcpArgs),
    /// Run as root: supervise `dune serve` and spawn sandboxed agents for it.
    Launcher(launcher::LauncherArgs),
    /// Ask the launcher to import a folder (a check that its socket answers).
    #[command(hide = true)]
    LauncherPing(launcher::PingArgs),
    /// Manage the owner account.
    Owner {
        #[command(subcommand)]
        command: OwnerCommand,
    },
}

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

#[derive(Debug, Subcommand)]
pub enum OwnerCommand {
    /// Set the owner password (read twice from the terminal, or once with --stdin).
    SetPassword {
        /// Data directory (defaults to `$DUNE_DATA_DIR`, then the platform data directory).
        #[arg(long, env = "DUNE_DATA_DIR")]
        data_dir: Option<PathBuf>,
        /// Read the password as one line from stdin, without confirmation.
        #[arg(long)]
        stdin: bool,
    },
}

/// Runs the parsed command line.
pub async fn execute(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        CliCommand::Serve(args) => {
            let data_dir = resolve_data_dir(args.data_dir)?;
            let spawner = spawner(
                args.launcher,
                args.unsandboxed_agents,
                args.projects_root,
                &data_dir,
            )?;

            let config = ServerConfig {
                listen: args.listen,
                data_dir,
                fixtures: args.fixtures,
                allowed_origins: clean_origins(args.allowed_origins),
                insecure_http: args.insecure_http,
                fixtures_tick: Duration::from_millis(args.fixtures_tick_ms),
                owner_password: owner_env::from_env()?,
                limits: args.limits.into_limits()?,
                spawner,
                sessions: Default::default(),
            };

            server::run(config, shutdown_signal()).await
        }
        CliCommand::Hold(args) => hold::execute(args).await,
        CliCommand::Acp(args) => acp::execute(args).await,
        CliCommand::Launcher(args) => launcher::execute(args).await,
        CliCommand::LauncherPing(args) => launcher::ping(args).await,
        CliCommand::Owner {
            command: OwnerCommand::SetPassword { data_dir, stdin },
        } => set_password(resolve_data_dir(data_dir)?, stdin).await,
    }
}

/// The spawner the flags select: the launcher, direct (unsandboxed) or none.
fn spawner(
    launcher: Option<PathBuf>,
    unsandboxed: bool,
    projects_root: Option<PathBuf>,
    data_dir: &Path,
) -> anyhow::Result<Option<Arc<dyn Spawner>>> {
    if projects_root
        .as_deref()
        .is_some_and(|root| root.as_os_str().is_empty())
    {
        anyhow::bail!("--projects-root must not be empty");
    }

    if launcher.is_some() && unsandboxed {
        anyhow::bail!("--launcher and --unsandboxed-agents exclude each other: pick one");
    }

    if let Some(socket) = launcher {
        tracing::info!(socket = %socket.display(), "agents run through the launcher");

        let root = projects_root.unwrap_or_else(|| launcher::DEFAULT_PROJECTS_ROOT.into());

        return Ok(Some(Arc::new(LauncherSpawner::new(socket, root))));
    }

    if !unsandboxed {
        return Ok(None);
    }

    let dune_bin = std::env::current_exe().context("cannot find the dune binary")?;
    let root = projects_root.unwrap_or_else(|| data_dir.join("projects"));
    let state = data_dir.join("agents");

    Ok(Some(Arc::new(DirectSpawner::new(root, state, dune_bin))))
}

/// Trims each origin and drops empty ones, so `"a, b,"` means `a` and `b`.
fn clean_origins(origins: Vec<String>) -> Vec<String> {
    origins
        .into_iter()
        .map(|origin| origin.trim().to_owned())
        .filter(|origin| !origin.is_empty())
        .collect()
}

fn resolve_data_dir(given: Option<PathBuf>) -> anyhow::Result<PathBuf> {
    given
        .or_else(default_data_dir)
        .context("cannot find a data directory; pass --data-dir")
}

fn read_password_from_stdin() -> anyhow::Result<String> {
    let mut line = String::new();

    std::io::stdin().read_line(&mut line)?;

    Ok(line.trim_end_matches(['\r', '\n']).to_owned())
}

fn read_password_interactively() -> anyhow::Result<String> {
    let password = rpassword::prompt_password("New owner password: ")?;

    if !password.is_empty() && rpassword::prompt_password("Repeat the password: ")? != password {
        anyhow::bail!("the passwords do not match");
    }

    Ok(password)
}

async fn set_password(data_dir: PathBuf, stdin: bool) -> anyhow::Result<()> {
    let password = if stdin {
        read_password_from_stdin()?
    } else {
        read_password_interactively()?
    };

    if password.is_empty() {
        anyhow::bail!("the password must not be empty");
    }

    let hash = auth::hash_password(&password)?;

    create_data_dir(&data_dir)
        .with_context(|| format!("cannot create data directory {}", data_dir.display()))?;
    let path = database_path(&data_dir);

    match Store::open(&path) {
        Ok(store) => {
            store
                .write(move |tx| owner::set_password_hash(tx, &hash, now_ms()))
                .await?;
        }
        // `dune serve` holds the store: write through SQLite's own locking.
        Err(StoreError::Locked) => owner::set_password_hash_unlocked(&path, &hash, now_ms())?,
        Err(err) => return Err(err.into()),
    }

    println!("Owner password updated.");

    Ok(())
}

/// Resolves on Ctrl-C or SIGTERM (what `docker stop` sends).
async fn shutdown_signal() {
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };

    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
    tracing::info!("shutting down");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_launcher_mode_projects_root_defaults_to_the_launchers() {
        let spawner = spawner(Some("/run/l.sock".into()), false, None, Path::new("/d"))
            .unwrap()
            .unwrap();

        assert_eq!(spawner.projects_root(), Some(Path::new("/work")));
    }

    #[test]
    fn an_empty_projects_root_is_refused() {
        for (launcher, unsandboxed) in [(Some(PathBuf::from("/run/l.sock")), false), (None, true)] {
            let refused = spawner(launcher, unsandboxed, Some(PathBuf::new()), Path::new("/d"));
            let message = refused
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default();

            assert!(message.contains("must not be empty"), "{message}");
        }
    }
}
