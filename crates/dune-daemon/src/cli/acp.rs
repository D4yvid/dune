//! `dune acp <engine>`: an ACP agent on stdio (see `dune_adapters`).

use clap::{Args, ValueEnum};
use dune_adapters::AdapterKind;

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

    // Until Tasks 13 and 14 land, the real engines are only named here.
    if kind != AdapterKind::Fake {
        anyhow::bail!("dune acp {}: not implemented yet", kind.as_str());
    }

    // The frame reads stdin on this thread; the runtime must not wait for it.
    tokio::task::spawn_blocking(move || {
        dune_adapters::serve(kind, std::io::stdin().lock(), std::io::stdout())
    })
    .await??;

    Ok(())
}
