//! The background services of the daemon: what runs beside the HTTP server.

use anyhow::Context;
use tokio::sync::oneshot;

use super::SharedState;
use crate::agents::init::InitService;
use crate::mcp::{McpService, listener};
use crate::quota::QuotaClock;

/// Running background services. Dropping it stops them and removes their files.
pub(super) struct Services {
    _mcp: Option<McpService>,
    _quota: Option<QuotaClock>,
    _init: Option<InitService>,
}

/// Lets the services that wait for the sessions to re-attach go on.
pub(super) struct Release(Vec<oneshot::Sender<()>>);

impl Release {
    pub(super) fn send(self) {
        for sender in self.0 {
            let _ = sender.send(());
        }
    }
}

/// Starts the services. The MCP socket opens only when agents can run. A socket that cannot
/// open stops the start when the config requires it (the launcher mode); otherwise it is
/// logged: each `dune mcp` then reports that it has no connection (see the server log). The
/// quota clock runs with the agents too: only they have sessions to wake.
///
/// The returned release lets the quota clock and the `/init` service go on: the caller sends once
/// the sessions are re-attached.
pub(super) async fn start(state: &SharedState) -> anyhow::Result<(Services, Option<Release>)> {
    if state.spawner.is_none() {
        let none = Services {
            _mcp: None,
            _quota: None,
            _init: None,
        };

        return Ok((none, None));
    }

    let (quota_release, quota_ready) = oneshot::channel();
    let (init_release, init_ready) = oneshot::channel();
    let quota = QuotaClock::start(state, quota_ready).await;
    let services = Services {
        _mcp: open_mcp(state)?,
        _quota: Some(quota),
        _init: Some(InitService::start(state, init_ready)),
    };

    Ok((services, Some(Release(vec![quota_release, init_release]))))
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
