//! A session's agent coming up and going away: the holder request, the connect, adopting the
//! opened connection, and closing.

use dune_proto::ErrorCode;
use dune_proto::model::session::SessionState;
use dune_store::sessions;
use tokio::sync::mpsc::error::SendError;
use tokio::time::Instant;

use super::connect::{Cancel, Conn, ConnectError, close_session, start_agent, stop_holder};
use super::events::exit_report;
use super::projects::{spawn_failure, unavailable};
use super::session::{Actor, Answer, Closing, Flow, Inner, Link, Up, Waiting};
use super::turn::{CLOSING, busy};
use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

impl Actor {
    pub(super) async fn begin_connect(
        &mut self,
        app: &SharedState,
        text: Option<String>,
        reply: Answer,
    ) {
        let planned = self.plan();
        let spawner = app.spawner.clone().ok_or_else(unavailable);
        let (plan, spawner) = match (planned, spawner) {
            (Ok(plan), Ok(spawner)) => (plan, spawner),
            (Err(failure), _) | (_, Err(failure)) => {
                let _ = reply.send(Err(failure));

                return;
            }
        };

        self.generation += 1;
        self.link = Link::Connecting;
        self.waiting = Some(Waiting { text, reply });
        self.set_state(app, SessionState::Starting, None).await;

        let (generation, inner) = (self.generation, self.inner.clone());
        let mut start = app.sessions.begin_start(&self.row.id);

        tokio::spawn(async move {
            if start.is_waiting() {
                let _ = inner.send(Inner::Waiting { generation });
            }

            // A task that ended, or a close that began, cancels the start.
            let result = start_agent(spawner, plan, &mut start, || inner.is_closed()).await;
            let sent = inner.send(Inner::Connected { generation, result });

            if let Err(SendError(Inner::Connected {
                result: Ok(conn), ..
            })) = sent
            {
                conn.client.kill();
            }

            drop(start);
        });
    }

    /// Says why a start takes long: it waits for the earlier start of the session.
    pub(super) async fn on_waiting(&mut self, app: &SharedState, generation: u64) {
        if generation == self.generation && matches!(self.link, Link::Connecting) {
            let note = "waiting for the previous start of this session to finish".to_owned();

            self.set_state(app, SessionState::Starting, Some(note))
                .await;
        }
    }

    pub(super) async fn on_connected(
        &mut self,
        app: &SharedState,
        generation: u64,
        result: Result<Conn, ConnectError>,
    ) -> Flow {
        if generation != self.generation || self.closing.is_some() {
            // A cancelled start: its agent is not wanted.
            if let Ok(conn) = result {
                conn.client.kill();
            }

            // A close waited for the start to settle (its holder is stopped by now): it ends.
            if generation == self.generation && self.closing.is_some() {
                return self.finish_close(app).await;
            }

            return Flow::Stay;
        }

        let waiting = self.waiting.take();

        match result {
            Ok(conn) => self.adopt(app, conn, waiting).await,
            Err(error) => {
                self.link = Link::Down;

                let (item, error, code) = self.connect_failure(app, error);

                self.fail(app, item.clone(), error).await;

                if let Some(waiting) = waiting {
                    let _ = waiting.reply.send(Err(Failure::new(code, &item)));
                }
            }
        }

        Flow::Stay
    }

    async fn adopt(&mut self, app: &SharedState, conn: Conn, mut waiting: Option<Waiting>) {
        let socket = conn.socket.display().to_string();

        self.row.acp_session_id = Some(conn.acp_id.clone());
        self.row.holder_socket = Some(socket.clone());
        self.events = Some(conn.events);
        self.link = Link::Up(Up {
            client: conn.client,
            acp_id: conn.acp_id.clone(),
            instruct: self.profile.engine == "acp-command",
        });
        self.persist.restart_seq();

        let (id, acp, token) = (
            self.row.id.clone(),
            conn.acp_id,
            self.row.resume_token.clone(),
        );

        let written = app
            .store
            .write(move |tx| {
                let now = now_ms();

                sessions::set_connection(tx, &id, &acp, token.as_deref(), &socket, now)?;
                sessions::set_connected_at(tx, &id, now)
            })
            .await;

        if let Err(error) = written {
            tracing::error!(%error, session = %self.row.id, "cannot store the connection");
        }

        self.save(app, true).await;
        self.set_state(app, SessionState::Idle, None).await;

        let text = waiting.as_mut().and_then(|waiting| waiting.text.take());

        match text {
            Some(text) => self.send_prompt(app, text).await,
            None => self.pump(app).await,
        }

        if let Some(waiting) = waiting {
            let _ = waiting.reply.send(Ok(self.session_reply()));
        }
    }

    /// The `Error` item, the session error and the reply code for a failed connect.
    fn connect_failure(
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

    pub(super) async fn on_close(&mut self, app: &SharedState, reply: Answer, join: bool) -> Flow {
        if let Some(closing) = &mut self.closing {
            // A delete waits for the close that runs; a second close is refused.
            if join {
                closing.joined.push(reply);
            } else {
                let _ = reply.send(Err(busy(CLOSING)));
            }

            return Flow::Stay;
        }

        self.closing = Some(Closing {
            reply,
            joined: Vec::new(),
            deadline: Instant::now() + self.timings.close_wait,
        });

        match &self.link {
            // The holder sends the exit frame once the agent is gone; the close ends there.
            Link::Up(up) => {
                up.client.kill();

                Flow::Stay
            }
            // A start in progress is waited for: its connect, told to cancel, stops the holder
            // it brought up (or finds none) and reports back, and the close ends there. Ending
            // the close first would leave that holder, and the folders it makes, behind a
            // delete. The close deadline bounds the wait.
            Link::Connecting => {
                let cancel = if join { Cancel::Delete } else { Cancel::Close };

                app.sessions.cancel_start(&self.row.id, cancel);

                Flow::Stay
            }
            // An attach to a holder that already runs: nothing is being made, so the close
            // ends now and its `close_session` stops that holder. The attach's result is
            // of an older generation.
            Link::Reattaching => {
                self.generation += 1;

                self.finish_close(app).await
            }
            Link::Down => self.finish_close(app).await,
        }
    }

    /// Stops an agent that sat idle: the connection goes first (so its exit is no error), then
    /// the holder. The session stays `idle` and its task is evicted as usual; the next prompt
    /// spawns a new holder, which resumes the agent from the stored resume token.
    pub(super) async fn reclaim(&mut self, app: &SharedState) {
        tracing::info!(session = %self.row.id, "stopping an idle agent");

        self.drop_link();
        self.kill_holder(app).await;
    }

    /// Stops the session's holder through the spawner.
    pub(super) async fn kill_holder(&self, app: &SharedState) {
        if let Some(spawner) = &app.spawner {
            stop_holder(spawner.as_ref(), &self.row.id).await;
        }
    }

    /// Ends the session: its connection goes, its holder is stopped and its session dir removed
    /// through the spawner (whether or not an agent was attached: one may still run), it is
    /// saved and closed, and the close (and a start it cancelled) are answered with the closed
    /// session.
    pub(super) async fn finish_close(&mut self, app: &SharedState) -> Flow {
        self.drop_link();

        if let Some(spawner) = &app.spawner {
            close_session(spawner.as_ref(), &self.row.id).await;
        }

        // Queued prompts go with the session; marked dropped, they are never sent later.
        self.queue.clear();

        let dropped = self.transcript.drop_pending();

        self.changed(&dropped);

        if !dropped.is_empty() {
            let count = dropped.len();
            let text = format!("{count} queued prompt(s) were not sent: the session was closed");
            let changes = self.transcript.push_error(text);

            self.changed(&changes);
        }

        self.persist.touch();
        self.save(app, true).await;
        self.set_state(app, SessionState::Closed, None).await;

        let mut replies: Vec<Answer> = Vec::new();

        if let Some(closing) = self.closing.take() {
            replies.push(closing.reply);
            replies.extend(closing.joined);
        }

        replies.extend(self.waiting.take().map(|waiting| waiting.reply));

        for reply in replies {
            let _ = reply.send(Ok(self.session_reply()));
        }

        Flow::Exit
    }
}
