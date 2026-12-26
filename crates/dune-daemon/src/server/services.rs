//! The background services of the daemon: what runs beside the HTTP server.

use anyhow::Context;
use tokio::sync::oneshot;

use super::SharedState;
use crate::mcp::{McpService, listener};
use crate::quota::QuotaClock;

/// Running background services. Dropping it stops them and removes their files.
pub(super) struct Services {
    _mcp: Option<McpService>,
    _quota: Option<QuotaClock>,
}

/// Starts the services. The MCP socket opens only when agents can run. A socket that cannot
/// open stops the start when the config requires it (the launcher mode); otherwise it is
/// logged: each `dune mcp` then reports that it has no connection (see the server log). The
/// quota clock runs with the agents too: only they have sessions to wake.
///
/// The returned sender releases the quota clock: the caller sends once the sessions are
/// re-attached.
pub(super) async fn start(
    state: &SharedState,
) -> anyhow::Result<(Services, Option<oneshot::Sender<()>>)> {
    if state.spawner.is_none() {
        let none = Services {
            _mcp: None,
            _quota: None,
        };

        return Ok((none, None));
    }

    let (release, ready) = oneshot::channel();
    let quota = QuotaClock::start(state, ready).await;
    let services = Services {
        _mcp: open_mcp(state)?,
        _quota: Some(quota),
    };

    Ok((services, Some(release)))
}

fn open_mcp(state: &SharedState) -> anyhow::Result<Option<McpService>> {
    let path = state.mcp_socket.clone();

    match listener::bind(&path) {
        Ok(socket) => {
            tracing::info!(socket = %path.display(), "the MCP socket is open");

            Ok(Some(McpService::start(socket, path, state.clone())))
        }
        Err(error) if state.services.mcp_required => {
            Err(error).with_context(|| format!("cannot open the MCP socket {}", path.display()))
        }
        Err(error) => {
            tracing::error!(%error, socket = %path.display(), "cannot open the MCP socket; agents cannot call the daemon");

            Ok(None)
        }
    }
}
