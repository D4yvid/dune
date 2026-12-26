//! Bringing a session's agent up, off the session task: start a holder, attach to it from the
//! start of its journal, and open the ACP session.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use dune_acp::client::{AcpClient, AcpError, AcpEvent};
use serde_json::Value;
use tokio::sync::mpsc::UnboundedReceiver;

use super::starts::Start;
use super::{HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner};

/// How long the agent gets to answer `initialize` and `session/new`.
pub(super) const OPEN_LIMIT: Duration = Duration::from_secs(60);
/// After an agent exits, its holder takes a moment to give up the socket; a respawn waits for it.
const CONFLICT_RETRIES: u32 = 20;
const CONFLICT_WAIT: Duration = Duration::from_millis(100);
/// How long a failed open waits for the agent's exit and its stderr.
const EXIT_WAIT: Duration = Duration::from_secs(2);
/// How long the spawner gets to stop a holder.
pub(super) const KILL_LIMIT: Duration = Duration::from_secs(5);

/// Why a start is cancelled, as the closing session task tells its connect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cancel {
    No,
    /// The session is being closed: the holder and its session dir go, the scratch dir stays.
    Close,
    /// The session is being deleted: everything the start made goes.
    Delete,
}

impl Cancel {
    fn code(self) -> u8 {
        match self {
            Self::No => 0,
            Self::Close => 1,
            Self::Delete => 2,
        }
    }

    fn of(code: u8) -> Self {
        match code {
            0 => Self::No,
            1 => Self::Close,
            _ => Self::Delete,
        }
    }
}

/// The cancel state shared between a session task and its connect.
#[derive(Clone, Debug, Default)]
pub(super) struct CancelFlag(Arc<AtomicU8>);

impl CancelFlag {
    /// Raises the state (a delete is never lowered to a close); returns what it was.
    pub fn raise(&self, cancel: Cancel) -> Cancel {
        Cancel::of(self.0.fetch_max(cancel.code(), Ordering::SeqCst))
    }

    /// Sets `to` only while the state is still `from`.
    pub fn replace(&self, from: Cancel, to: Cancel) {
        let _ = self
            .0
            .compare_exchange(from.code(), to.code(), Ordering::SeqCst, Ordering::SeqCst);
    }

    pub fn get(&self) -> Cancel {
        Cancel::of(self.0.load(Ordering::SeqCst))
    }
}

/// What a connect needs, captured so it runs off the session task.
pub(super) struct Plan {
    pub request: HolderRequest,
    /// The `_meta.dune` of `session/new`.
    pub meta: Value,
    /// The base branch of a worktree session, for the cleanup of a cancelled start.
    pub worktree_base: Option<String>,
}

/// An opened agent session.
pub(super) struct Conn {
    pub client: AcpClient,
    pub events: UnboundedReceiver<AcpEvent>,
    pub acp_id: String,
    pub socket: PathBuf,
    /// The agent's work dir, as the agent sees it.
    pub cwd: PathBuf,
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

/// Brings the agent up for `start`: after the earlier start of the session has settled (bounded),
/// unless this one was cancelled meanwhile; a cancelled start never spawns. A delete still asks
/// the spawner to clear what the earlier start left (its scratch dir, say). `closed` tells
/// that the session task is gone.
pub(super) async fn start_agent(
    spawner: Arc<dyn Spawner>,
    plan: Plan,
    start: &mut Start,
    closed: impl Fn() -> bool,
) -> Result<Conn, ConnectError> {
    start
        .after_previous(spawner.start_limit())
        .await
        .map_err(|stuck| ConnectError::Agent(stuck.to_string()))?;

    let flag = start.cancel.clone();
    let cancelled = || match flag.get() {
        Cancel::No if closed() => Cancel::Close,
        other => other,
    };

    match cancelled() {
        Cancel::No => connect(spawner, plan, cancelled).await,
        Cancel::Close => Err(cancelled_start()),
        Cancel::Delete => {
            let (project, base) = (&plan.request.project, &plan.worktree_base);

            delete_session(
                spawner.as_ref(),
                &plan.request.session,
                (project.as_deref(), base.as_deref()),
            )
            .await;

            Err(cancelled_start())
        }
    }
}

fn cancelled_start() -> ConnectError {
    ConnectError::Agent("the start was cancelled".to_owned())
}

/// Brings the agent up. `cancelled` is asked once the holder runs: a start nobody waits for any
/// more cleans up after itself (a close stops the holder and removes its session dir; a delete
/// removes everything) instead of opening a session, even when it settles after the close gave
/// up waiting.
async fn connect(
    spawner: Arc<dyn Spawner>,
    plan: Plan,
    cancelled: impl Fn() -> Cancel,
) -> Result<Conn, ConnectError> {
    let session = plan.request.session.clone();
    let project = plan.request.project.clone();
    let base = plan.worktree_base.clone();
    let handle = spawn(spawner.as_ref(), plan.request)
        .await
        .map_err(ConnectError::Spawn)?;

    match cancelled() {
        Cancel::No => {}
        Cancel::Close => {
            close_session(spawner.as_ref(), &session).await;

            return Err(cancelled_start());
        }
        Cancel::Delete => {
            delete_session(
                spawner.as_ref(),
                &session,
                (project.as_deref(), base.as_deref()),
            )
            .await;

            return Err(cancelled_start());
        }
    }

    let attached = AcpClient::attach(&handle.socket, 0).await;
    let (client, mut events, _hello) = match attached {
        Ok(attached) => attached,
        Err(error) => {
            // The holder runs, but this daemon cannot reach it: stop it, so it does not linger.
            stop_holder(spawner.as_ref(), &session).await;

            return Err(ConnectError::Agent(format!(
                "cannot attach to the agent: {error}"
            )));
        }
    };

    match client
        .open_session(&handle.cwd, Vec::new(), plan.meta, OPEN_LIMIT)
        .await
    {
        Ok(acp_id) => Ok(Conn {
            client,
            events,
            acp_id,
            socket: handle.socket,
            cwd: handle.cwd,
        }),
        Err(error) => {
            // An agent that refused stays up in its holder; stop it so a retry can respawn.
            client.kill();

            Err(failed_open(error, &mut events).await)
        }
    }
}

/// Stops the holder of `session` through the spawner, for at most [`KILL_LIMIT`].
pub(super) async fn stop_holder(spawner: &dyn Spawner, session: &str) {
    bounded(session, "stop", KILL_LIMIT, spawner.kill_holder(session)).await;
}

/// Stops the holder of the closed `session` and removes its session dir through the spawner,
/// for at most [`KILL_LIMIT`].
pub(super) async fn close_session(spawner: &dyn Spawner, session: &str) {
    bounded(session, "close", KILL_LIMIT, spawner.close_session(session)).await;
}

/// Deletes the closed `session` for good: `(project folder, worktree base)` as the spawner takes
/// them.
pub(super) async fn delete_session(
    spawner: &dyn Spawner,
    session: &str,
    (project, base): (Option<&str>, Option<&str>),
) {
    let call: SpawnFuture<'_, ()> = Box::pin(async move {
        spawner
            .delete_session(session, project, base)
            .await
            .map(drop)
    });

    // A delete runs git steps (up to the spawner's own limit): it is not cut at the kill limit.
    bounded(session, "delete", spawner.delete_limit(), call).await;
}

/// Runs the spawner call `call`, to `what` the holder of `session`, for at most `limit`.
async fn bounded(session: &str, what: &str, limit: Duration, call: SpawnFuture<'_, ()>) {
    match tokio::time::timeout(limit, call).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::error!(%error, %session, "cannot {what} the holder"),
        Err(_) => tracing::error!(%session, "cannot {what} the holder: timed out"),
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

    // An agent that exited at once may also break the pipe of the request first: its exit
    // explains either.
    match (error, tail) {
        (AcpError::Exited | AcpError::Socket(_), Some(tail)) => ConnectError::Exited(tail),
        (error, _) => ConnectError::Agent(format!("the agent did not open a session: {error}")),
    }
}
