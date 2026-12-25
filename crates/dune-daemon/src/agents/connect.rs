//! Bringing a session's agent up, off the session task: start a holder, attach to it from the
//! start of its journal, and open the ACP session.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use dune_acp::client::{AcpClient, AcpError, AcpEvent};
use serde_json::Value;
use tokio::sync::mpsc::UnboundedReceiver;

use super::{HolderHandle, HolderRequest, SpawnError, Spawner};

/// How long the agent gets to answer `initialize` and `session/new`.
const OPEN_LIMIT: Duration = Duration::from_secs(60);
/// After an agent exits, its holder takes a moment to give up the socket; a respawn waits for it.
const CONFLICT_RETRIES: u32 = 20;
const CONFLICT_WAIT: Duration = Duration::from_millis(100);
/// How long a failed open waits for the agent's exit and its stderr.
const EXIT_WAIT: Duration = Duration::from_secs(2);

/// What a connect needs, captured so it runs off the session task.
pub(super) struct Plan {
    pub request: HolderRequest,
    /// The `_meta.dune` of `session/new`.
    pub meta: Value,
}

/// An opened agent session.
pub(super) struct Conn {
    pub client: AcpClient,
    pub events: UnboundedReceiver<AcpEvent>,
    pub acp_id: String,
    pub socket: PathBuf,
}

#[derive(Debug)]
pub(super) enum ConnectError {
    /// The holder did not start.
    Spawn(SpawnError),
    /// The agent exited while opening; the text is its stderr tail.
    Exited(String),
    /// The agent did not open a session.
    Agent(String),
}

pub(super) async fn connect(spawner: Arc<dyn Spawner>, plan: Plan) -> Result<Conn, ConnectError> {
    let handle = spawn(spawner.as_ref(), plan.request)
        .await
        .map_err(ConnectError::Spawn)?;

    let (client, mut events, _hello) = AcpClient::attach(&handle.socket, 0)
        .await
        .map_err(|error| ConnectError::Agent(format!("cannot attach to the agent: {error}")))?;

    match client
        .open_session(&handle.cwd, Vec::new(), plan.meta, OPEN_LIMIT)
        .await
    {
        Ok(acp_id) => Ok(Conn {
            client,
            events,
            acp_id,
            socket: handle.socket,
        }),
        Err(error) => {
            // An agent that refused stays up in its holder; stop it so a retry can respawn.
            client.kill();

            Err(failed_open(error, &mut events).await)
        }
    }
}

/// Starts the holder, waiting out the holder of an agent that just exited.
async fn spawn(spawner: &dyn Spawner, request: HolderRequest) -> Result<HolderHandle, SpawnError> {
    let mut retries = 0;

    loop {
        match spawner.spawn_holder(request.clone()).await {
            Err(SpawnError::Conflict(_)) if retries < CONFLICT_RETRIES => {
                retries += 1;
                tokio::time::sleep(CONFLICT_WAIT).await;
            }
            other => return other,
        }
    }
}

/// Why the open failed: the agent's stderr when it exited by itself, else the error.
async fn failed_open(error: AcpError, events: &mut UnboundedReceiver<AcpEvent>) -> ConnectError {
    let exit = async {
        while let Some(event) = events.recv().await {
            match event {
                AcpEvent::Exited(tail) => return Some(tail),
                AcpEvent::Disconnected => return None,
                _ => {}
            }
        }

        None
    };

    let tail = tokio::time::timeout(EXIT_WAIT, exit).await.ok().flatten();

    match (error, tail) {
        (AcpError::Exited, Some(tail)) => ConnectError::Exited(tail),
        (error, _) => ConnectError::Agent(format!("the agent did not open a session: {error}")),
    }
}
