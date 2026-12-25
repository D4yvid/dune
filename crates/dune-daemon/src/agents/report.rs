//! What a session shows: its state changes, its items and its wire form.

use dune_core::transcript::Changes;
use dune_proto::model::session::{EngineKind, Session, SessionState};
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Event, Reply};
use dune_store::sessions::{self, SessionRow};

use super::session::Actor;
use crate::hub::now_ms;
use crate::server::{AppState, SharedState};

impl Actor {
    /// Records a state change and announces it; nothing happens when nothing changed.
    pub(super) async fn set_state(
        &mut self,
        app: &SharedState,
        state: SessionState,
        error: Option<String>,
    ) {
        let name = state_name(state);

        if self.row.state == name && self.row.error == error {
            return;
        }

        self.row.state = name.to_owned();
        self.row.error = error.clone();
        self.row.updated_at = now_ms();

        let (id, now) = (self.row.id.clone(), self.row.updated_at);
        let written = app
            .store
            .write(move |tx| sessions::set_state(tx, &id, name, error.as_deref(), now))
            .await;

        if let Err(error) = written {
            tracing::error!(%error, session = %self.row.id, "cannot store the session state");
        }

        self.announce(app);
    }

    pub(super) fn announce(&self, app: &SharedState) {
        publish(app, Event::SessionUpdated(wire(&self.row, self.engine)));
    }

    /// Publishes every item `changes` names.
    pub(super) fn publish_items(&self, app: &SharedState, changes: &Changes) {
        for &index in changes {
            let item = self.transcript.items.get(index);

            if let (Some(item), Ok(index)) = (item, u32::try_from(index)) {
                publish(
                    app,
                    Event::SessionItem {
                        session_id: self.row.id.clone(),
                        index,
                        item: item.clone(),
                    },
                );
            }
        }
    }

    pub(super) fn session_reply(&self) -> Reply {
        Reply::Session {
            session: wire(&self.row, self.engine),
        }
    }

    pub(super) async fn save(&mut self, app: &SharedState, force: bool) {
        let saved = self
            .persist
            .save(&app.store, &self.row, &self.transcript, force)
            .await;

        if let Err(error) = saved {
            tracing::error!(%error, session = %self.row.id, "cannot save the transcript");
        }
    }
}

fn publish(app: &AppState, event: Event) {
    if let Err(error) = app.hub.publish(event) {
        tracing::error!(%error, "cannot publish a session event");
    }
}

/// The most items one `session.transcript` page holds.
const MAX_PAGE: u32 = 500;

/// Up to `limit` items (at most [`MAX_PAGE`]) from `from`.
pub(crate) fn page(items: &[SessionItem], from: u32, limit: u32) -> Reply {
    let total = u32::try_from(items.len()).unwrap_or(u32::MAX);
    let start = usize::try_from(from.min(total)).unwrap_or(usize::MAX);
    let count = usize::try_from(limit.min(MAX_PAGE)).unwrap_or(0);

    Reply::SessionTranscript {
        items: items.iter().skip(start).take(count).cloned().collect(),
        from,
        total,
    }
}

pub(crate) fn state_name(state: SessionState) -> &'static str {
    match state {
        SessionState::Starting => "starting",
        SessionState::Idle => "idle",
        SessionState::Working => "working",
        SessionState::WaitingOwner => "waiting_owner",
        SessionState::Closed => "closed",
        SessionState::Error => "error",
        SessionState::Unknown => "unknown",
    }
}

fn parse_state(name: &str) -> SessionState {
    match name {
        "starting" => SessionState::Starting,
        "idle" => SessionState::Idle,
        "working" => SessionState::Working,
        "waiting_owner" => SessionState::WaitingOwner,
        "closed" => SessionState::Closed,
        "error" => SessionState::Error,
        _ => SessionState::Unknown,
    }
}

/// A stored session as the wire shows it.
pub(crate) fn wire(row: &SessionRow, engine: EngineKind) -> Session {
    Session {
        id: row.id.clone(),
        project_id: row.project_id.clone(),
        profile_id: row.profile_id.clone(),
        engine,
        title: row.title.clone(),
        state: parse_state(&row.state),
        error: row.error.clone(),
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}
