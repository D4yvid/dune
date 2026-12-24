//! Command-line interface of the `dune` binary.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use clap::{Args, Parser, Subcommand};
use dune_store::{Store, StoreError, owner};

use crate::auth;
use crate::config::{DEFAULT_LISTEN, ServerConfig, database_path, default_data_dir};
use crate::hub::now_ms;
use crate::server;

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
    /// Manage the owner account.
    Owner {
        #[command(subcommand)]
        command: OwnerCommand,
    },
}

#[derive(Debug, Args)]
pub struct ServeArgs {
    /// Address to listen on.
    #[arg(long, default_value = DEFAULT_LISTEN)]
    pub listen: SocketAddr,
    /// Data directory (defaults to the platform data directory).
    #[arg(long)]
    pub data_dir: Option<PathBuf>,
    /// Serve fake data for frontend development.
    #[arg(long)]
    pub fixtures: bool,
    /// Origin allowed to open the WebSocket; repeat for several.
    #[arg(long = "allowed-origin")]
    pub allowed_origins: Vec<String>,
    /// Send the device cookie without `Secure` (plain-HTTP testing only).
    #[arg(long)]
    pub insecure_http: bool,
    /// Milliseconds between live events in fixtures mode.
    #[arg(long, default_value_t = 2000, hide = true)]
    pub fixtures_tick_ms: u64,
}

#[derive(Debug, Subcommand)]
pub enum OwnerCommand {
    /// Set the owner password (read twice from the terminal).
    SetPassword {
        /// Data directory (defaults to the platform data directory).
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
}

/// Runs the parsed command line.
pub async fn execute(cli: Cli) -> anyhow::Result<()> {
    match cli.command {
        CliCommand::Serve(args) => {
            let config = ServerConfig {
                listen: args.listen,
                data_dir: resolve_data_dir(args.data_dir)?,
                fixtures: args.fixtures,
                allowed_origins: args.allowed_origins,
                insecure_http: args.insecure_http,
                fixtures_tick: Duration::from_millis(args.fixtures_tick_ms),
            };

            server::run(config, shutdown_signal()).await
        }
        CliCommand::Owner {
            command: OwnerCommand::SetPassword { data_dir },
        } => set_password(resolve_data_dir(data_dir)?).await,
    }
}

fn resolve_data_dir(given: Option<PathBuf>) -> anyhow::Result<PathBuf> {
    given
        .or_else(default_data_dir)
        .context("cannot find a data directory; pass --data-dir")
}

async fn set_password(data_dir: PathBuf) -> anyhow::Result<()> {
    let password = rpassword::prompt_password("New owner password: ")?;

    if password.is_empty() {
        anyhow::bail!("the password must not be empty");
    }

    if rpassword::prompt_password("Repeat the password: ")? != password {
        anyhow::bail!("the passwords do not match");
    }

    let hash = auth::hash_password(&password)?;

    std::fs::create_dir_all(&data_dir)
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
