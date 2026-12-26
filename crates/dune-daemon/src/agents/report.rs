//! What a session shows: its state changes, its items and its wire form.

use dune_core::transcript::Changes;
use dune_proto::model::session::{EngineKind, Session, SessionState, WorkMode};
use dune_proto::model::transcript::SessionItem;
use dune_proto::{Event, Reply};
use dune_store::sessions::{self, SessionRow};

use super::session::Actor;
use crate::hub::now_ms;
use crate::server::{AppState, SharedState};

impl Actor {
    /// Records a state change and announces it; nothing happens when nothing changed. The item
    /// events gathered so far are published first, either way: a state is set where a turn, a
    /// connection or the session ends.
    pub(super) async fn set_state(
        &mut self,
        app: &SharedState,
        state: SessionState,
        error: Option<String>,
    ) {
        // An account that sleeps keeps its sessions asleep: nothing makes one idle meanwhile.
        let state = match state {
            SessionState::Idle if self.sleep_until.is_some() => SessionState::Sleeping,
            other => other,
        };
        let name = state_name(state);

        self.flush(app);

        let cleared = self.notice.take().is_some();

        if self.row.state == name && self.row.error == error && !cleared {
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

    /// Publishes the session; the item events gathered so far go first.
    pub(super) fn announce(&mut self, app: &SharedState) {
        self.flush(app);
        publish(app, Event::SessionUpdated(self.view()));
    }

    /// The notice of the first connect (a new worktree's checkout warnings), recorded in the
    /// transcript so it lasts (it replays and survives a restart); returned for the session's
    /// transient notice too.
    pub(super) fn record_start_notice(&mut self) -> Option<String> {
        let notice = self.start_notice.take()?;
        let changes = self.transcript.push_notice(notice.clone());

        self.changed(&changes);

        Some(notice)
    }

    /// Items changed outside any holder line: saved, and published at the next flush.
    pub(super) fn changed(&mut self, changes: &Changes) {
        self.persist.changed(changes);
        self.outbox.add(changes);
    }

    /// Items changed by the events of a holder line, whose seq follows.
    pub(super) fn folded(&mut self, changes: &Changes) {
        self.persist.folded(changes);
        self.outbox.add(changes);
    }

    /// Publishes the queued item events, each item once with its latest state, in index order.
    pub(super) fn flush(&mut self, app: &SharedState) {
        for index in self.outbox.take() {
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
            session: self.view(),
        }
    }

    /// The session as the wire shows it now.
    fn view(&self) -> Session {
        let asleep = self.row.state == "sleeping";

        Session {
            notice: self.notice.clone(),
            sleep_until: self.sleep_until.filter(|_| asleep),
            ..wire(&self.row, self.engine)
        }
    }

    /// Saves; false when the save failed (`Persist` logs it and schedules the retry).
    pub(super) async fn save(&mut self, app: &SharedState, force: bool) -> bool {
        self.persist
            .save(&app.store, &self.row, &self.transcript, force)
            .await
            .is_ok()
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
        SessionState::Sleeping => "sleeping",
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
        "sleeping" => SessionState::Sleeping,
        "closed" => SessionState::Closed,
        "error" => SessionState::Error,
        _ => SessionState::Unknown,
    }
}

fn parse_mode(name: &str) -> WorkMode {
    match name {
        "project-root" => WorkMode::ProjectRoot,
        "worktree" => WorkMode::Worktree,
        _ => WorkMode::Unknown,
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
        notice: None,
        created_at: row.created_at,
        updated_at: row.updated_at,
        mode: parse_mode(&row.mode),
        workdir: row.workdir.clone(),
        branch: row.branch.clone(),
        base: row.base_branch.clone(),
        sleep_until: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worktree_row_shows_its_mode_folder_and_branches() {
        let mut row = SessionRow {
            id: "s_1".into(),
            project_id: None,
            profile_id: "e_1".into(),
            title: "t".into(),
            state: "idle".into(),
            error: None,
            acp_session_id: None,
            resume_token: None,
            holder_socket: None,
            last_applied_seq: 0,
            created_at: 1,
            updated_at: 1,
            mode: "worktree".into(),
            workdir: Some("/work/wt".into()),
            branch: Some("dune/s_1".into()),
            base_branch: Some("main".into()),
            mcp_token_hash: None,
            cut: false,
        };
        let session = wire(&row, EngineKind::ClaudeCode);

        assert_eq!(session.mode, WorkMode::Worktree);
        assert_eq!(session.workdir.as_deref(), Some("/work/wt"));
        assert_eq!(session.branch.as_deref(), Some("dune/s_1"));
        assert_eq!(session.base.as_deref(), Some("main"));

        row.mode = "later".into();

        assert_eq!(wire(&row, EngineKind::ClaudeCode).mode, WorkMode::Unknown);
    }
}
