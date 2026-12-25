//! `dune hold`: the detached session holder (see `dune_acp::hold`).

use std::path::PathBuf;

use anyhow::Context;
use clap::Args;

#[derive(Debug, Args)]
pub struct HoldArgs {
    /// Session id, for logs.
    #[arg(long)]
    session: String,
    /// Directory that holds `hold.sock`.
    #[arg(long)]
    dir: PathBuf,
    /// Working directory of the agent.
    #[arg(long)]
    cwd: PathBuf,
    /// The agent program and its arguments, after `--`.
    #[arg(last = true, required = true, num_args = 1..)]
    command: Vec<String>,
}

pub async fn execute(args: HoldArgs) -> anyhow::Result<()> {
    let mut command = args.command.into_iter();
    let program = command.next().context("missing agent program")?;
    let hold = dune_acp::hold::HoldArgs {
        session: args.session,
        dir: args.dir,
        cwd: args.cwd,
        program,
        args: command.collect(),
    };

    tokio::task::spawn_blocking(move || dune_acp::hold::run(hold))
        .await
        .context("holder task failed")??;

    Ok(())
}
