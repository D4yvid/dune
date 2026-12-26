//! `dune mcp`: the MCP server an engine starts inside the agent's sandbox.

use std::io::{stdin, stdout};
use std::path::PathBuf;

use anyhow::Context;
use dune_mcp::{Bridge, ToolContext};

pub fn execute() -> anyhow::Result<()> {
    let root = std::env::current_dir().context("cannot read the work dir")?;
    let ctx = ToolContext {
        root,
        base: env("DUNE_BASE_BRANCH"),
        bridge: connect(),
    };

    dune_mcp::serve(stdin().lock(), stdout().lock(), ctx)?;

    Ok(())
}

/// The bridge to the daemon, when the sandbox gave this server a socket and a token.
/// A refused connection leaves the bridge tools answering with an error.
fn connect() -> Option<Bridge> {
    let socket = env("DUNE_MCP_SOCKET")?;
    let token = env("DUNE_MCP_TOKEN")?;

    match Bridge::connect(&PathBuf::from(socket), &token) {
        Ok(bridge) => Some(bridge),
        Err(err) => {
            eprintln!("dune mcp: no connection to the daemon: {err}");

            None
        }
    }
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}
