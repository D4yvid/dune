//! The background services of the daemon: what runs beside the HTTP server.

use anyhow::Context;

use super::SharedState;
use crate::mcp::{McpService, listener};

/// Running background services. Dropping it stops them and removes their files.
pub(super) struct Services {
    _mcp: Option<McpService>,
}

/// Starts the services. The MCP socket opens only when agents can run. A socket that cannot
/// open stops the start when the config requires it (the launcher mode); otherwise it is
/// logged: each `dune mcp` then reports that it has no connection (see the server log).
pub(super) fn start(state: &SharedState) -> anyhow::Result<Services> {
    if state.spawner.is_none() {
        return Ok(Services { _mcp: None });
    }

    let path = state.mcp_socket.clone();

    match listener::bind(&path) {
        Ok(socket) => {
            tracing::info!(socket = %path.display(), "the MCP socket is open");

            Ok(Services {
                _mcp: Some(McpService::start(socket, path, state.clone())),
            })
        }
        Err(error) if state.services.mcp_required => {
            Err(error).with_context(|| format!("cannot open the MCP socket {}", path.display()))
        }
        Err(error) => {
            tracing::error!(%error, socket = %path.display(), "cannot open the MCP socket; agents cannot call the daemon");

            Ok(Services { _mcp: None })
        }
    }
}
