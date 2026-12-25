//! One live session: a task that owns its transcript, its agent connection and its state. Every
//! command on the session and every agent event goes through it, one at a time.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use dune_acp::client::{AcpClient, AcpError, AcpEvent};
use dune_core::transcript::Transcript;
use dune_proto::Reply;
use dune_proto::model::session::EngineKind;
use dune_proto::model::transcript::SessionItem;
use dune_store::profiles::ProfileRow;
use dune_store::projects::ProjectRow;
use dune_store::sessions::SessionRow;
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

use super::connect::{Conn, ConnectError};
use super::persist::Persist;
use super::report::page;
use crate::server::{AppState, Failure, SharedState};

/// Where a session command's answer goes.
pub(crate) type Answer = oneshot::Sender<Result<Reply, Failure>>;

/// A command for a session task.
pub(crate) enum Op {
    /// Brings the agent up if it is not, then sends `text` (a bare start has none).
    Prompt {
        text: Option<String>,
        reply: Answer,
    },
    Answer {
        request_id: String,
        option_id: String,
        reply: Answer,
    },
    Close {
        reply: Answer,
    },
    Transcript {
        from: u32,
        limit: u32,
        reply: Answer,
    },
}

/// What a session task starts from.
pub(crate) struct Seed {
    pub row: SessionRow,
    pub profile: ProfileRow,
    pub engine: EngineKind,
    pub project: Option<ProjectRow>,
    pub items: Vec<SessionItem>,
}

/// Results of work the task started, tagged with the connection generation they belong to (moe
/// ADR 0033): one from an older connection is ignored.
pub(super) enum Inner {
    Connected {
        generation: u64,
        result: Result<Conn, ConnectError>,
    },
    TurnDone {
        generation: u64,
        result: Result<Value, AcpError>,
    },
}

pub(super) enum Link {
    Down,
    Connecting,
    Up(Up),
}

pub(super) struct Up {
    pub client: AcpClient,
    pub acp_id: String,
    /// The harness rule still has to lead the next prompt (acp-command profiles only).
    pub instruct: bool,
}

/// A prompt, or a bare start, waiting for the agent to come up.
pub(super) struct Waiting {
    pub text: Option<String>,
    pub reply: Answer,
}

pub(super) struct Closing {
    pub reply: Answer,
    pub deadline: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flow {
    Stay,
    Exit,
}

pub(crate) struct Actor {
    /// Weak, so a stopped server drops its state (and its store lock) while sessions still run.
    app: Weak<AppState>,
    token: u64,
    pub(super) row: SessionRow,
    pub(super) profile: ProfileRow,
    pub(super) engine: EngineKind,
    pub(super) project: Option<ProjectRow>,
    pub(super) transcript: Transcript,
    pub(super) persist: Persist,
    ops: mpsc::UnboundedReceiver<Op>,
    pub(super) events: Option<mpsc::UnboundedReceiver<AcpEvent>>,
    pub(super) inner: mpsc::UnboundedSender<Inner>,
    inner_rx: mpsc::UnboundedReceiver<Inner>,
    pub(super) generation: u64,
    pub(super) link: Link,
    /// When the running turn started.
    pub(super) turn: Option<Instant>,
    /// Unanswered permission requests: the id as text (as the item has it) to the JSON id.
    pub(super) permissions: HashMap<String, Value>,
    pub(super) waiting: Option<Waiting>,
    pub(super) closing: Option<Closing>,
}

enum Input {
    Op(Option<Op>),
    Event(Option<AcpEvent>),
    Inner(Option<Inner>),
    Save,
    CloseTimeout,
}

impl Actor {
    /// Starts the task; the manager keeps the returned sender under `token`.
    pub(crate) fn spawn(app: &SharedState, seed: Seed, token: u64) -> mpsc::UnboundedSender<Op> {
        let (ops_tx, ops) = mpsc::unbounded_channel();
        let (inner, inner_rx) = mpsc::unbounded_channel();
        let transcript = Transcript {
            items: seed.items,
            resume_token: seed.row.resume_token.clone(),
            title: None,
        };

        let actor = Actor {
            app: Arc::downgrade(app),
            token,
            persist: Persist::new(seed.row.last_applied_seq, seed.row.resume_token.clone()),
            row: seed.row,
            profile: seed.profile,
            engine: seed.engine,
            project: seed.project,
            transcript,
            ops,
            events: None,
            inner,
            inner_rx,
            generation: 0,
            link: Link::Down,
            turn: None,
            permissions: HashMap::new(),
            waiting: None,
            closing: None,
        };

        tokio::spawn(actor.run());

        ops_tx
    }

    async fn run(mut self) {
        loop {
            let input = tokio::select! {
                op = self.ops.recv() => Input::Op(op),
                event = next_event(self.events.as_mut()) => Input::Event(event),
                inner = self.inner_rx.recv() => Input::Inner(inner),
                () = sleep_until(self.persist.due()) => Input::Save,
                () = sleep_until(self.closing.as_ref().map(|c| c.deadline)) => Input::CloseTimeout,
            };

            let Some(app) = self.app.upgrade() else {
                return;
            };

            if self.step(&app, input).await == Flow::Exit {
                app.sessions.remove(&self.row.id, self.token);

                return;
            }
        }
    }

    async fn step(&mut self, app: &SharedState, input: Input) -> Flow {
        match input {
            Input::Op(None) => Flow::Exit,
            Input::Op(Some(op)) => self.on_op(app, op).await,
            Input::Event(event) => {
                let event = event.unwrap_or(AcpEvent::Disconnected);

                self.on_event(app, event).await
            }
            Input::Inner(Some(Inner::Connected { generation, result })) => {
                self.on_connected(app, generation, result).await;

                Flow::Stay
            }
            Input::Inner(Some(Inner::TurnDone { generation, result })) => {
                self.on_turn_done(app, generation, result).await
            }
            // The task holds a sender itself, so this channel never ends.
            Input::Inner(None) => Flow::Stay,
            Input::Save => {
                self.save(app, false).await;

                Flow::Stay
            }
            Input::CloseTimeout => {
                tracing::warn!(session = %self.row.id, "the agent did not exit after the kill");

                self.finish_close(app).await
            }
        }
    }

    async fn on_op(&mut self, app: &SharedState, op: Op) -> Flow {
        match op {
            Op::Prompt { text, reply } => self.on_prompt(app, text, reply).await,
            Op::Answer {
                request_id,
                option_id,
                reply,
            } => {
                let answered = self.answer(app, &request_id, &option_id).await;

                let _ = reply.send(answered);
            }
            Op::Close { reply } => return self.on_close(app, reply).await,
            Op::Transcript { from, limit, reply } => {
                let _ = reply.send(Ok(page(&self.transcript.items, from, limit)));
            }
        }

        Flow::Stay
    }
}

async fn next_event(events: Option<&mut mpsc::UnboundedReceiver<AcpEvent>>) -> Option<AcpEvent> {
    match events {
        Some(events) => events.recv().await,
        None => std::future::pending().await,
    }
}

async fn sleep_until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => std::future::pending().await,
    }
}
