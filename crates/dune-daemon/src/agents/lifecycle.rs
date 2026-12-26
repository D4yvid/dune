//! A session's agent coming up and going away: the holder request, the connect, adopting the
//! opened connection, and closing.

use std::collections::BTreeMap;
use std::path::Path;

use dune_proto::ErrorCode;
use dune_proto::model::session::SessionState;
use dune_store::sessions;
use serde_json::json;
use tokio::sync::mpsc::error::SendError;
use tokio::time::Instant;

use super::HolderRequest;
use super::connect::{Conn, ConnectError, Plan, close_session, connect, stop_holder};
use super::events::exit_report;
use super::instructions::instructions;
use super::profiles::{engine_argv, engine_kind};
use super::projects::{spawn_failure, unavailable};
use super::seed::corrupt;
use super::session::{Actor, Answer, Closing, Flow, Inner, Link, Up, Waiting};
use super::turn::{CLOSING, busy};
use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

impl Actor {
    /// The holder request and the open meta for this session.
    fn plan(&self) -> Result<Plan, Failure> {
        let project = self.row.project_id.as_deref();
        let folder = self.project.as_ref().and_then(|project| {
            Path::new(&project.path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });

        Ok(Plan {
            request: HolderRequest {
                session: self.row.id.clone(),
                engine_argv: engine_argv(&self.profile).map_err(corrupt)?,
                engine_kind: engine_kind(&self.profile).map_err(corrupt)?,
                project: folder,
                account: Some(self.profile.account.clone()),
                env: BTreeMap::new(),
                worktree: false,
            },
            meta: json!({
                "model": self.profile.model,
                "permission_mode": "bypassPermissions",
                "resume": self.row.resume_token,
                "instructions": instructions(&self.profile.name, project, &self.row.id),
            }),
        })
    }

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

        tokio::spawn(async move {
            // A task that ended (the session was closed) cancels the connect.
            let result = connect(spawner, plan, || inner.is_closed()).await;
            let sent = inner.send(Inner::Connected { generation, result });

            if let Err(SendError(Inner::Connected {
                result: Ok(conn), ..
            })) = sent
            {
                conn.client.kill();
            }
        });
    }

    pub(super) async fn on_connected(
        &mut self,
        app: &SharedState,
        generation: u64,
        result: Result<Conn, ConnectError>,
    ) {
        if generation != self.generation {
            // A cancelled start: its agent is not wanted.
            if let Ok(conn) = result {
                conn.client.kill();
            }

            return;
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

    pub(super) async fn on_close(&mut self, app: &SharedState, reply: Answer) -> Flow {
        if self.closing.is_some() {
            let _ = reply.send(Err(busy(CLOSING)));

            return Flow::Stay;
        }

        self.closing = Some(Closing {
            reply,
            deadline: Instant::now() + self.timings.close_wait,
        });

        match &self.link {
            // The holder sends the exit frame once the agent is gone; the close ends there.
            Link::Up(up) => {
                up.client.kill();

                Flow::Stay
            }
            // A start in progress is dropped: its result is of an older generation, and its
            // connect, which sees the task gone, stops the holder it brought up.
            Link::Connecting => {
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

        let replies = [
            self.closing.take().map(|closing| closing.reply),
            self.waiting.take().map(|waiting| waiting.reply),
        ];

        for reply in replies.into_iter().flatten() {
            let _ = reply.send(Ok(self.session_reply()));
        }

        Flow::Exit
    }
}
