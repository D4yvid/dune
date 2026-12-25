//! A session's agent coming up and going away: the holder request, the connect, adopting the
//! opened connection, and closing.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use dune_proto::ErrorCode;
use dune_proto::model::session::SessionState;
use dune_store::sessions;
use serde_json::json;
use tokio::time::Instant;

use super::HolderRequest;
use super::connect::{Conn, ConnectError, Plan, connect};
use super::events::exit_report;
use super::instructions::instructions;
use super::profiles::{engine_argv, engine_kind};
use super::projects::{spawn_failure, unavailable};
use super::seed::corrupt;
use super::session::{Actor, Answer, Closing, Flow, Inner, Link, Up, Waiting};
use super::turn::{CLOSING, STARTING, busy};
use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

/// How long a closed session's agent gets to exit after the kill.
const CLOSE_WAIT: Duration = Duration::from_secs(10);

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
            let result = connect(spawner, plan).await;
            let _ = inner.send(Inner::Connected { generation, result });
        });
    }

    pub(super) async fn on_connected(
        &mut self,
        app: &SharedState,
        generation: u64,
        result: Result<Conn, ConnectError>,
    ) {
        if generation != self.generation {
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

    async fn adopt(&mut self, app: &SharedState, conn: Conn, waiting: Option<Waiting>) {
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
                sessions::set_connection(tx, &id, &acp, token.as_deref(), &socket, now_ms())
            })
            .await;

        if let Err(error) = written {
            tracing::error!(%error, session = %self.row.id, "cannot store the connection");
        }

        self.save(app, true).await;
        self.set_state(app, SessionState::Idle, None).await;

        let Some(waiting) = waiting else {
            return;
        };

        if let Some(text) = waiting.text {
            self.send_prompt(app, text).await;
        }

        let _ = waiting.reply.send(Ok(self.session_reply()));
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
        if self.closing.is_some() || matches!(self.link, Link::Connecting) {
            let refusal = if self.closing.is_some() {
                CLOSING
            } else {
                STARTING
            };

            let _ = reply.send(Err(busy(refusal)));

            return Flow::Stay;
        }

        self.closing = Some(Closing {
            reply,
            deadline: Instant::now() + CLOSE_WAIT,
        });

        match &self.link {
            // The holder sends the exit frame once the agent is gone; the close ends there.
            Link::Up(up) => {
                up.client.kill();

                Flow::Stay
            }
            _ => self.finish_close(app).await,
        }
    }

    pub(super) async fn finish_close(&mut self, app: &SharedState) -> Flow {
        self.drop_link();
        self.persist.touch();
        self.save(app, true).await;
        self.set_state(app, SessionState::Closed, None).await;

        if let Some(closing) = self.closing.take() {
            let _ = closing.reply.send(Ok(self.session_reply()));
        }

        Flow::Exit
    }
}
