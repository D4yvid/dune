//! `dune acp <engine>`: an ACP agent on stdio (see `dune_adapters`).

use std::sync::Arc;

use clap::{Args, ValueEnum};
use dune_adapters::{AdapterError, AdapterKind, ServeOptions};

/// The shell's status for a command that is not installed.
const NOT_FOUND_STATUS: i32 = 127;

#[derive(Debug, Args)]
pub struct AcpArgs {
    /// The engine to speak for.
    engine: Engine,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Engine {
    Claude,
    Codex,
    Fake,
}

impl From<Engine> for AdapterKind {
    fn from(engine: Engine) -> Self {
        match engine {
            Engine::Claude => Self::Claude,
            Engine::Codex => Self::Codex,
            Engine::Fake => Self::Fake,
        }
    }
}

pub async fn execute(args: AcpArgs) -> anyhow::Result<()> {
    let kind = AdapterKind::from(args.engine);

    // Until Task 14 lands, Codex is only named here.
    if kind == AdapterKind::Codex {
        anyhow::bail!("dune acp {}: not implemented yet", kind.as_str());
    }

    // The engine exiting on its own ends the adapter with its status: the holder then reports
    // the agent's exit and its stderr tail.
    let options = ServeOptions {
        on_engine_exit: Some(Arc::new(|status| std::process::exit(status))),
        ..ServeOptions::default()
    };

    // The frame reads stdin on this thread; the runtime must not wait for it.
    let served = tokio::task::spawn_blocking(move || {
        dune_adapters::serve_with(kind, options, std::io::stdin().lock(), std::io::stdout())
    })
    .await?;

    match served {
        // The line the daemon looks for: `dune-adapter: not found: <engine>`.
        Err(error @ AdapterError::NotFound(_)) => {
            eprintln!("dune-adapter: {error}");
            std::process::exit(NOT_FOUND_STATUS)
        }
        other => Ok(other?),
    }
}
