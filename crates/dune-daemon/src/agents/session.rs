//! One live session: a task that owns its transcript, its agent connection and its state. Every
//! command on the session and every agent event goes through it, one at a time.

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use dune_acp::client::AcpEvent;
use dune_core::transcript::Transcript;
use dune_proto::model::session::EngineKind;
use dune_store::profiles::ProfileRow;
use dune_store::projects::ProjectRow;
use dune_store::sessions::SessionRow;
use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::SessionTimings;
pub(crate) use super::ops::{Answer, Op, Seed};
pub(super) use super::ops::{Closing, Flow, Inner, Link, Turn, Up, Waiting};
use super::outbox::Outbox;
use super::persist::Persist;
use super::queue::PromptQueue;
use super::report::page;
use crate::server::{AppState, SharedState};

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
    pub(super) turn: Option<Turn>,
    /// How many turns this task started; the id of the latest.
    pub(super) turns: u64,
    pub(super) queue: PromptQueue,
    /// Re-attaches after a lost connection since the agent last sent a line.
    pub(super) reattaches: u32,
    /// Unanswered permission requests: the id as text (as the item has it) to the JSON id.
    pub(super) permissions: HashMap<String, Value>,
    pub(super) waiting: Option<Waiting>,
    pub(super) closing: Option<Closing>,
    /// Item events not published yet.
    pub(super) outbox: Outbox,
    /// When the task last had something to do.
    active: Instant,
    pub(super) timings: SessionTimings,
}

enum Input {
    Op(Option<Op>),
    Event(Option<AcpEvent>),
    Inner(Option<Inner>),
    Save,
    Flush,
    CloseTimeout,
    CancelTimeout,
    Evict,
}

impl Actor {
    /// Starts the task; the manager keeps the returned sender under `token`.
    pub(crate) fn spawn(app: &SharedState, seed: Seed, token: u64) -> mpsc::UnboundedSender<Op> {
        let (ops_tx, ops) = mpsc::unbounded_channel();
        let (inner, inner_rx) = mpsc::unbounded_channel();
        let timings = app.sessions.timings();
        let mut transcript = Transcript {
            items: seed.items,
            resume_token: seed.row.resume_token.clone(),
            title: None,
        };

        // A closed session's queued prompts were dropped with it.
        let queue = match seed.row.state.as_str() {
            "closed" => PromptQueue::default(),
            _ => PromptQueue::from_items(&transcript.items),
        };

        // Without a holder to re-attach to, permission requests still open in the store can
        // never be answered.
        let expired = if seed.live {
            Vec::new()
        } else {
            transcript.expire_permissions()
        };

        let mut actor = Actor {
            app: Arc::downgrade(app),
            token,
            persist: Persist::new(
                seed.row.last_applied_seq,
                seed.row.resume_token.clone(),
                transcript.items.len(),
            ),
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
            turns: 0,
            queue,
            reattaches: 0,
            permissions: HashMap::new(),
            waiting: None,
            closing: None,
            outbox: Outbox::new(timings.flush),
            active: Instant::now(),
            timings,
        };

        actor.persist.changed(&expired);
        actor.outbox.add(&expired);

        if seed.live {
            actor.begin_reattach(false);
        }

        tokio::spawn(actor.run());

        ops_tx
    }

    async fn run(mut self) {
        loop {
            let evict_at = self.evict_at();
            let input = tokio::select! {
                op = self.ops.recv() => Input::Op(op),
                event = next_event(self.events.as_mut()) => Input::Event(event),
                inner = self.inner_rx.recv() => Input::Inner(inner),
                () = sleep_until(self.persist.due()) => Input::Save,
                () = sleep_until(self.outbox.due()) => Input::Flush,
                () = sleep_until(self.closing.as_ref().map(|c| c.deadline)) => Input::CloseTimeout,
                () = sleep_until(self.turn.as_ref().and_then(|t| t.cancel_by)) => Input::CancelTimeout,
                () = sleep_until(evict_at) => Input::Evict,
            };

            let Some(app) = self.app.upgrade() else {
                return;
            };

            if matches!(input, Input::Op(_) | Input::Event(_) | Input::Inner(_)) {
                self.active = Instant::now();
            }

            if self.step(&app, input).await == Flow::Exit {
                self.flush(&app);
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
            Input::Inner(Some(Inner::TurnDone {
                generation,
                turn,
                result,
            })) => self.on_turn_done(app, generation, turn, result).await,
            Input::Inner(Some(Inner::Steered {
                index,
                text,
                result,
            })) => {
                self.on_steered(app, index, text, result).await;

                Flow::Stay
            }
            Input::Inner(Some(Inner::Reattached {
                generation,
                lost,
                result,
            })) => {
                self.on_reattached(app, generation, lost, result).await;

                Flow::Stay
            }
            // The task holds a sender itself, so this channel never ends.
            Input::Inner(None) => Flow::Stay,
            timer => self.on_timer(app, timer).await,
        }
    }

    async fn on_timer(&mut self, app: &SharedState, timer: Input) -> Flow {
        match timer {
            Input::Save => {
                self.save(app, false).await;

                Flow::Stay
            }
            Input::Flush => {
                self.flush(app);

                Flow::Stay
            }
            Input::CloseTimeout => {
                tracing::warn!(session = %self.row.id, "the agent did not exit after the kill");

                self.kill_holder(app).await;
                self.finish_close(app).await
            }
            Input::CancelTimeout => {
                self.on_cancel_timeout(app).await;

                Flow::Stay
            }
            // The next command loads the session from the store again; a failed save keeps the
            // task, which retries it.
            Input::Evict if self.save(app, true).await => Flow::Exit,
            _ => Flow::Stay,
        }
    }

    /// When the task may end for lack of use: never while an agent is connected or coming up,
    /// or a close or a turn runs.
    fn evict_at(&self) -> Option<Instant> {
        let quiet = matches!(self.link, Link::Down)
            && self.waiting.is_none()
            && self.closing.is_none()
            && self.turn.is_none();

        quiet.then(|| self.active + self.timings.idle_ttl)
    }

    async fn on_op(&mut self, app: &SharedState, op: Op) -> Flow {
        match op {
            Op::Prompt { text, reply } => self.on_prompt(app, text, reply).await,
            Op::Steer { text, reply } => self.on_steer(app, text, reply).await,
            Op::Stop { reply } => {
                self.on_stop(app).await;

                let _ = reply.send(Ok(dune_proto::Reply::Ok));
            }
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
