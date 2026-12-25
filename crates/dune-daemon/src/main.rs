//! The dune daemon binary.

use clap::Parser;
use dune_daemon::cli::{Cli, CliCommand, execute};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::writer::BoxMakeWriter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    let cli = Cli::parse();
    // `dune acp` speaks ACP on stdout: its log goes to stderr.
    let writer = if matches!(cli.command, CliCommand::Acp(_)) {
        BoxMakeWriter::new(std::io::stderr)
    } else {
        BoxMakeWriter::new(std::io::stdout)
    };

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .init();

    execute(cli).await
}
