//! Re-attaching to holders that outlived their connection: a task that starts on a session
//! whose holder still listens (see `revive`), and a task whose connection was lost. The attach replays the holder's journal from the session's replay point, so every
//! line is folded exactly once.

use std::collections::HashMap;
use std::path::Path;

use dune_acp::client::{AcpClient, AcpError};
use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use dune_store::sessions::SessionRow;
use serde_json::{Value, json};
use tokio::sync::mpsc::error::SendError;
use tokio::sync::oneshot;
use tokio::time::Instant;

use super::ops::Reattach;
use super::session::{Actor, Flow, Inner, Link, Turn, Up};
use crate::server::SharedState;

const GAP: &str = "some agent output was lost while dune was down";
const INTERRUPTED: &str = "the agent stopped while dune was down; its turn was interrupted";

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
            // Its prompt was sent by an earlier run: any response to it is an orphan.
            self.turn = Some(Turn {
                id: self.turns,
                started: Instant::now(),
                cancel_by: None,
                request: None,
                steers: Vec::new(),
            });
        }

        self.generation += 1;
        self.link = Link::Reattaching;

        let (generation, inner, app) = (self.generation, self.inner.clone(), self.app.clone());
        let (socket, from) = (self.row.holder_socket.clone(), self.persist.applied());

        tokio::spawn(async move {
            let result = attach(socket, from).await;
            let sent = inner.send(Inner::Reattached {
                generation,
                lost,
                result,
            });

            // The task ended meanwhile. While the server runs, the session was closed and its
            // agent is not wanted; a server that stopped leaves the agent to the next run.
            if let Err(SendError(Inner::Reattached {
                result: Ok(conn), ..
            })) = sent
                && app.upgrade().is_some()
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
    ) -> Flow {
        // A newer attach is on its way: this connection is dropped, the agent stays.
        if generation != self.generation {
            return Flow::Stay;
        }

        // A close that began meanwhile owns the session: no state is published under it.
        if self.closing.is_some() {
            if let Ok(conn) = result {
                conn.client.kill();
            }

            return self.finish_close(app).await;
        }

        match checked(result, self.persist.applied()) {
            Ok(conn) => self.adopt_holder(app, conn).await,
            Err(error) => self.not_reattached(app, lost, &error).await,
        }

        Flow::Stay
    }

    /// A lost connection that cannot be re-attached puts the session in `error`; at daemon
    /// start, a holder that cannot be attached is stopped (it may still run) and leaves the
    /// session `idle`: a turn it was in ends `cancelled` with an `Error` item (its tools
    /// settle failed), and queued prompts bring a new agent up.
    async fn not_reattached(&mut self, app: &SharedState, lost: bool, error: &str) {
        tracing::warn!(%error, session = %self.row.id, "cannot re-attach to the holder");

        if lost {
            return self.lost(app).await;
        }

        self.kill_holder(app).await;
        self.link = Link::Down;
        self.events = None;

        if self.turn.is_some() {
            // The agent is gone: its turn will never end by itself.
            let changes = self.transcript.push_error(INTERRUPTED.to_owned());

            self.changed(&changes);
            self.end_turn(app, &json!({"stopReason": "cancelled"}))
                .await;
        }

        self.drop_link();
        self.set_state(app, SessionState::Idle, None).await;

        if !self.queue.is_empty() && self.sleep_until.is_none() {
            // Nobody waits for this start: its answer is dropped.
            let (reply, _) = oneshot::channel();

            self.begin_connect(app, None, reply).await;
        }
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
            // The same agent: it owes the rule only if no prompt reached it yet.
            instruct: std::mem::take(&mut self.reinstruct),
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
