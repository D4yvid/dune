//! What the agent sends, folded into the session: transcript updates, permission requests, the
//! replay point, and the end of the connection.

use dune_acp::client::AcpEvent;
use dune_proto::ErrorCode;
use dune_proto::model::session::SessionState;
use dune_store::sessions;
use serde_json::json;
use tokio::sync::mpsc::error::TryRecvError;

use super::connect::ConnectError;
use super::projects::spawn_failure;
use super::session::{Actor, Flow, Link};
use crate::hub::now_ms;
use crate::server::SharedState;

/// The adapter's stderr line when its engine binary is missing: `dune-adapter: not found: <engine>`.
const NOT_FOUND: &str = "dune-adapter: not found:";
const LOST: &str = "lost the connection to the agent holder";
/// How often in a row a lost connection is re-attached without a line from the agent between.
const MAX_REATTACHES: u32 = 3;

impl Actor {
    /// The `Error` item, the session error and the reply code for a failed connect.
    pub(super) fn connect_failure(
        &self,
        app: &SharedState,
        error: ConnectError,
    ) -> (String, String, ErrorCode) {
        match error {
            ConnectError::Spawn(error) => {
                let code = error.code();
                let failure = spawn_failure(app, error);
                let message = failure.message().to_owned();

                (message.clone(), message, code)
            }
            ConnectError::Exited(tail) => {
                let (item, error) = exit_report(&tail, &self.profile.engine);

                (item, error, ErrorCode::Internal)
            }
            ConnectError::Agent(message) => (message.clone(), message, ErrorCode::Internal),
        }
    }

    pub(super) async fn on_event(&mut self, app: &SharedState, event: AcpEvent) -> Flow {
        match event {
            AcpEvent::Update(params) => {
                self.note_limits(app, &params);

                let changes = self.transcript.apply(&params);

                self.folded(&changes);
                self.sync_meta(app).await;
            }
            AcpEvent::Permission { id, params } => {
                let changes = self.transcript.push_permission(&id, &params);

                self.permissions.insert(id.to_string(), id);
                self.folded(&changes);
                self.set_state(app, SessionState::WaitingOwner, None).await;
            }
            AcpEvent::Orphan(message) => self.on_orphan(app, &message).await,
            AcpEvent::Seq(seq) => {
                self.reattaches = 0;

                if self.persist.seq(seq) {
                    self.save(app, false).await;
                }
            }
            AcpEvent::Oversized { bytes } => {
                let text = format!("an agent message of {bytes} bytes was too large and is lost");
                let changes = self.transcript.push_error(text);

                self.folded(&changes);
            }
            AcpEvent::Exited(tail) => return self.on_exited(app, &tail).await,
            AcpEvent::Disconnected => return self.on_lost(app).await,
        }

        Flow::Stay
    }

    /// Handles every event already queued: those of the lines before a prompt response, which
    /// must be folded before the turn ends.
    pub(super) async fn drain(&mut self, app: &SharedState) -> Flow {
        loop {
            let next = match self.events.as_mut() {
                Some(events) => events.try_recv(),
                None => return Flow::Stay,
            };

            let event = match next {
                Ok(event) => event,
                Err(TryRecvError::Empty) => return Flow::Stay,
                Err(TryRecvError::Disconnected) => AcpEvent::Disconnected,
            };

            if self.on_event(app, event).await == Flow::Exit {
                return Flow::Exit;
            }
        }
    }

    /// Keeps the title and the resume token the agent reported.
    async fn sync_meta(&mut self, app: &SharedState) {
        if self.transcript.resume_token != self.row.resume_token {
            self.row.resume_token = self.transcript.resume_token.clone();
            self.persist.touch();
        }

        let Some(title) = self.transcript.title.clone() else {
            return;
        };

        if title == self.row.title {
            return;
        }

        self.row.title = title.clone();
        self.row.updated_at = now_ms();

        let (id, now) = (self.row.id.clone(), self.row.updated_at);
        let written = app
            .store
            .write(move |tx| sessions::set_title(tx, &id, &title, now))
            .await;

        if let Err(error) = written {
            tracing::error!(%error, session = %self.row.id, "cannot store the session title");
        }

        self.announce(app);
    }

    /// Forgets the connection and everything that lived on it. Its open permission requests
    /// can no longer be answered: they are marked expired.
    pub(super) fn drop_link(&mut self) {
        self.link = Link::Down;
        self.events = None;
        self.turn = None;
        self.permissions.clear();

        let changes = self.transcript.expire_permissions();

        self.changed(&changes);
    }

    async fn on_exited(&mut self, app: &SharedState, tail: &str) -> Flow {
        self.drop_link();

        if self.closing.is_some() {
            return self.finish_close(app).await;
        }

        let (item, error) = exit_report(tail, &self.profile.engine);

        self.fail(app, item, error).await;

        Flow::Stay
    }

    /// The connection ended without the holder's exit frame, so the agent may still run: the
    /// session re-attaches from its replay point, keeping its turn, its open permission requests
    /// and its queue. After [`MAX_REATTACHES`] in a row without a line from the agent, the
    /// session gives up on the holder instead (see [`Actor::lost`]).
    async fn on_lost(&mut self, app: &SharedState) -> Flow {
        if self.closing.is_some() {
            self.drop_link();

            return self.finish_close(app).await;
        }

        if self.reattaches < MAX_REATTACHES {
            if let Link::Up(up) = &self.link {
                self.reinstruct = up.instruct;
            }

            self.reattaches += 1;
            self.events = None;
            self.begin_reattach(true);

            return Flow::Stay;
        }

        self.lost(app).await;

        Flow::Stay
    }

    /// Gives up on the holder: the connection and its turn (`cancelled`) end, the holder is
    /// stopped (its agent must not go on working unseen, nor block the next start), and the
    /// session goes to `error`. The next prompt spawns a new holder.
    pub(super) async fn lost(&mut self, app: &SharedState) {
        // The turn will never end by itself: it ends `cancelled`, its tools settle failed.
        self.settle_turn(&json!({"stopReason": "cancelled"}));
        self.drop_link();
        self.kill_holder(app).await;
        self.fail(app, LOST.to_owned(), LOST.to_owned()).await;
    }

    /// A response to a request this connection never sent: the prompt of a turn that began
    /// before a re-attach. One with a `stopReason` ends the running turn when it answers that
    /// turn's prompt (any prompt, for a turn an earlier run started).
    async fn on_orphan(&mut self, app: &SharedState, message: &serde_json::Value) {
        let result = &message["result"];
        let answers = self.turn.as_ref().is_some_and(|turn| {
            turn.request
                .is_none_or(|request| message["id"].as_u64() == Some(request))
        });

        if answers && result["stopReason"].is_string() {
            return self.end_turn(app, result).await;
        }

        tracing::debug!(session = %self.row.id, %message, "response to no pending request");
    }

    /// Adds the `Error` item `item`, saves, and puts the session in `error` with `error`.
    pub(super) async fn fail(&mut self, app: &SharedState, item: String, error: String) {
        let changes = self.transcript.push_error(item);

        self.changed(&changes);
        self.save(app, true).await;
        self.set_state(app, SessionState::Error, Some(error)).await;
    }
}

/// The `Error` item and the session error for an agent that exited with the stderr `tail`;
/// `engine` names the engine when the adapter's not-found line does not.
pub(super) fn exit_report(tail: &str, engine: &str) -> (String, String) {
    let missing = tail
        .lines()
        .find_map(|line| line.trim().strip_prefix(NOT_FOUND));

    if let Some(missing) = missing {
        let name = Some(missing.trim())
            .filter(|name| !name.is_empty())
            .unwrap_or(engine);

        let text = format!("{name} is not installed for the agent user");

        return (text.clone(), text);
    }

    match tail.lines().map(str::trim).rfind(|line| !line.is_empty()) {
        Some(line) => (format!("agent exited: {line}"), line.to_owned()),
        None => ("agent exited".to_owned(), "the agent exited".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exit_reports_the_last_stderr_line() {
        assert_eq!(
            exit_report("warming up\nboom\n\n", "acp-command"),
            ("agent exited: boom".to_owned(), "boom".to_owned())
        );
        assert_eq!(
            exit_report("  \n", "acp-command"),
            ("agent exited".to_owned(), "the agent exited".to_owned())
        );
    }

    #[test]
    fn a_missing_engine_is_not_installed() {
        let expected = "claude-code is not installed for the agent user".to_owned();

        assert_eq!(
            exit_report("dune-adapter: not found: claude-code\n", "codex"),
            (expected.clone(), expected)
        );
        assert_eq!(
            exit_report("dune-adapter: not found:\n", "codex").1,
            "codex is not installed for the agent user"
        );
    }
}
