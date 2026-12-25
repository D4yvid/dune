//! Re-attaching to holders that outlived their connection: at daemon start, for every session
//! whose holder still listens, and on a task's first load of such a session; and after a lost
//! connection. The attach replays the holder's journal from the session's replay point, so every
//! line is folded exactly once.

use std::collections::HashMap;
use std::path::Path;

use dune_acp::client::{AcpClient, AcpError};
use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use dune_store::sessions::{self, SessionRow};
use serde_json::Value;
use tokio::net::UnixStream;
use tokio::sync::mpsc::error::SendError;
use tokio::time::Instant;

use super::ops::Reattach;
use super::seed;
use super::session::{Actor, Inner, Link, Seed, Turn, Up};
use crate::server::{Failure, SharedState};

const GAP: &str = "some agent output was lost while dune was down";
/// The states of sessions whose holder may still run their agent.
const LIVE_STATES: [&str; 3] = ["idle", "working", "waiting_owner"];

/// The holder socket of a session that may have a holder to re-attach to.
fn candidate(row: &SessionRow) -> Option<&str> {
    let live = LIVE_STATES.contains(&row.state.as_str()) && row.acp_session_id.is_some();

    live.then_some(row.holder_socket.as_deref()).flatten()
}

async fn listens(socket: &str) -> bool {
    UnixStream::connect(socket).await.is_ok()
}

/// A stored session for a new task; `live` when its holder still listens.
pub(super) async fn load(state: &SharedState, id: &str) -> Result<Seed, Failure> {
    let mut seed = seed::load(state, id).await?;

    if let Some(socket) = candidate(&seed.row) {
        seed.live = listens(socket).await;
    }

    Ok(seed)
}

/// At daemon start: a task re-attaches to every session whose holder still listens. A session
/// whose holder is gone goes to `idle`; its next prompt spawns a new holder with the resume token.
pub(crate) async fn reattach_all(state: SharedState) {
    if state.spawner.is_none() {
        return;
    }

    let rows = match state
        .read(|reader| sessions::list_sessions(reader, None))
        .await
    {
        Ok(rows) => rows,
        Err(error) => return listing_failed(&error),
    };

    for row in rows {
        if let Err(failure) = revive(&state, &row).await {
            tracing::error!(session = %row.id, error = failure.message(), "cannot re-attach");
        }
    }
}

fn listing_failed(error: &anyhow::Error) {
    tracing::error!(%error, "cannot list the sessions to re-attach");
}

/// Starts the task of a stored session whose holder listens, or puts it in `idle`.
async fn revive(state: &SharedState, row: &SessionRow) -> Result<(), Failure> {
    let Some(socket) = candidate(row) else {
        return Ok(());
    };

    if listens(socket).await {
        return state.sessions.revive(state, &row.id).await.map(drop);
    }

    seed::set_stored(state, &row.id, SessionState::Idle)
        .await
        .map(drop)
}

/// The attach, unless the holder has not journaled this session's output (it is some other
/// holder, which is stopped).
fn checked(result: Result<Reattach, AcpError>, applied: u64) -> Result<Reattach, String> {
    let conn = result.map_err(|error| error.to_string())?;

    if conn.hello.last < applied {
        conn.client.kill();

        return Err("the holder has lost this session's output".to_owned());
    }

    Ok(conn)
}

/// The permission requests of `items` still waiting for an answer: the id as text to the JSON id.
fn open_permissions(items: &[SessionItem]) -> HashMap<String, Value> {
    items
        .iter()
        .filter_map(|item| match item {
            SessionItem::Permission {
                request_id,
                answer: None,
                expired: false,
                ..
            } => serde_json::from_str(request_id)
                .ok()
                .map(|id| (request_id.clone(), id)),
            _ => None,
        })
        .collect()
}

/// Whether the stored session was in a turn that has not ended: its last item that is not a
/// queued prompt is no `TurnEnd`.
fn turn_open(row: &SessionRow, items: &[SessionItem]) -> bool {
    let working = matches!(row.state.as_str(), "working" | "waiting_owner");
    let last = items
        .iter()
        .rfind(|item| !matches!(item, SessionItem::User { pending: true, .. }));

    working && last.is_some_and(|item| !matches!(item, SessionItem::TurnEnd { .. }))
}

impl Actor {
    /// Attaches to the session's holder from the replay point, off the task. `lost` when a live
    /// connection broke; else the task starts on a session whose holder listens.
    pub(super) fn begin_reattach(&mut self, lost: bool) {
        if !lost && self.turn.is_none() && turn_open(&self.row, &self.transcript.items) {
            self.turns += 1;
            self.turn = Some(Turn {
                id: self.turns,
                started: Instant::now(),
                cancel_by: None,
            });
        }

        self.generation += 1;
        self.link = Link::Connecting;

        let (generation, inner) = (self.generation, self.inner.clone());
        let (socket, from) = (self.row.holder_socket.clone(), self.persist.applied());

        tokio::spawn(async move {
            let result = attach(socket, from).await;
            let sent = inner.send(Inner::Reattached {
                generation,
                lost,
                result,
            });

            // The session ended meanwhile; its agent is not wanted.
            if let Err(SendError(Inner::Reattached {
                result: Ok(conn), ..
            })) = sent
            {
                conn.client.kill();
            }
        });
    }

    pub(super) async fn on_reattached(
        &mut self,
        app: &SharedState,
        generation: u64,
        lost: bool,
        result: Result<Reattach, AcpError>,
    ) {
        if generation != self.generation {
            if let Ok(conn) = result {
                conn.client.kill();
            }

            return;
        }

        match checked(result, self.persist.applied()) {
            Ok(conn) => self.adopt_holder(app, conn).await,
            Err(error) => self.not_reattached(app, lost, &error).await,
        }
    }

    /// A lost connection that cannot be re-attached puts the session in `error`; at daemon
    /// start, a holder that is gone leaves it `idle`.
    async fn not_reattached(&mut self, app: &SharedState, lost: bool, error: &str) {
        tracing::warn!(%error, session = %self.row.id, "cannot re-attach to the holder");

        if lost {
            return self.lost(app).await;
        }

        self.drop_link();
        self.set_state(app, SessionState::Idle, None).await;
    }

    /// Takes the re-attached connection: a gap in the replay is reported, open permission
    /// requests can be answered again, and the turn goes on (a stopped one is cancelled now).
    async fn adopt_holder(&mut self, app: &SharedState, conn: Reattach) {
        if conn.hello.oldest > self.persist.applied().saturating_add(1) {
            let changes = self.transcript.push_error(GAP.to_owned());

            self.changed(&changes);
        }

        self.events = Some(conn.events);
        self.link = Link::Up(Up {
            client: conn.client,
            acp_id: self.row.acp_session_id.clone().unwrap_or_default(),
            // The agent is the one that already had the harness rule.
            instruct: false,
        });
        self.permissions = open_permissions(&self.transcript.items);

        let Some(turn) = &self.turn else {
            self.set_state(app, SessionState::Idle, None).await;

            return self.pump(app).await;
        };

        if turn.cancel_by.is_some() {
            self.cancel(app).await;
        }

        let state = if self.permissions.is_empty() {
            SessionState::Working
        } else {
            SessionState::WaitingOwner
        };

        self.set_state(app, state, None).await;
    }
}

async fn attach(socket: Option<String>, from: u64) -> Result<Reattach, AcpError> {
    let socket = socket.ok_or_else(|| AcpError::Protocol("no holder socket".to_owned()))?;
    let (client, events, hello) = AcpClient::attach(Path::new(&socket), from).await?;

    Ok(Reattach {
        client,
        events,
        hello,
    })
}

#[cfg(test)]
mod tests;
