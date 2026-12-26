//! The background services of the daemon: what runs beside the HTTP server.

use super::SharedState;
use crate::mcp::{McpService, listener};

/// Running background services. Dropping it stops them and removes their files.
pub(super) struct Services {
    _mcp: Option<McpService>,
}

/// Starts the services. The MCP socket opens only when agents can run. A socket that cannot
/// open is logged, not fatal: the daemon, like with an unreachable launcher, still serves, and
/// each `dune mcp` then reports that it has no connection (see the server log).
pub(super) fn start(state: &SharedState) -> Services {
    let mcp = state.spawner.is_some().then(|| open_mcp(state)).flatten();

    Services { _mcp: mcp }
}

fn open_mcp(state: &SharedState) -> Option<McpService> {
    let path = state.mcp_socket.clone();

    match listener::bind(&path) {
        Ok(socket) => {
            tracing::info!(socket = %path.display(), "the MCP socket is open");

            Some(McpService::start(socket, path, state.clone()))
        }
        Err(error) => {
            tracing::error!(%error, socket = %path.display(), "cannot open the MCP socket; agents cannot call the daemon");

            None
        }
    }
}
