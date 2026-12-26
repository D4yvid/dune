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
use crate::server::{AppState, SharedState};

pub(crate) struct Actor {
    /// Weak, so a stopped server drops its state (and its store lock) while sessions still run.
    pub(super) app: Weak<AppState>,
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
    /// The harness rule still has to lead the next prompt once the agent is re-attached.
    pub(super) reinstruct: bool,
    /// Unanswered permission requests: the id as text (as the item has it) to the JSON id.
    pub(super) permissions: HashMap<String, Value>,
    pub(super) waiting: Option<Waiting>,
    /// A non-error status detail the session shows until its state changes.
    pub(super) notice: Option<String>,
    /// The notice to show once the agent is up (a new worktree's checkout warnings).
    pub(super) start_notice: Option<String>,
    pub(super) closing: Option<Closing>,
    /// Until when (unix ms) the session's account sleeps, while it does: nothing is sent to the
    /// agent meanwhile.
    pub(super) sleep_until: Option<u64>,
    /// Item events not published yet.
    pub(super) outbox: Outbox,
    /// When the task last had something to do.
    active: Instant,
    pub(super) timings: SessionTimings,
}

pub(super) enum Input {
    Op(Option<Op>),
    Event(Option<AcpEvent>),
    Inner(Option<Inner>),
    Save,
    Flush,
    CloseTimeout,
    CancelTimeout,
    Evict,
    Reclaim,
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

        // Every close goes through a task, which marks the queued prompts dropped: a closed
        // session queues nothing.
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

        let sleep_until = app
            .quota
            .sleeping(&seed.profile.engine, &seed.profile.account);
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
            reinstruct: seed.instruct,
            permissions: HashMap::new(),
            waiting: None,
            notice: None,
            start_notice: seed.notice,
            closing: None,
            sleep_until,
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
            let (evict_at, reclaim_at) = (self.evict_at(), self.reclaim_at());
            let input = tokio::select! {
                op = self.ops.recv() => Input::Op(op),
                event = next_event(self.events.as_mut()) => Input::Event(event),
                inner = self.inner_rx.recv() => Input::Inner(inner),
                () = sleep_until(self.persist.due()) => Input::Save,
                () = sleep_until(self.outbox.due()) => Input::Flush,
                () = sleep_until(self.closing.as_ref().map(|c| c.deadline)) => Input::CloseTimeout,
                () = sleep_until(self.turn.as_ref().and_then(|t| t.cancel_by)) => Input::CancelTimeout,
                () = sleep_until(evict_at) => Input::Evict,
                () = sleep_until(reclaim_at) => Input::Reclaim,
            };

            let Some(app) = self.app.upgrade() else {
                return;
            };

            if self.is_activity(&input) {
                self.active = Instant::now();
            }

            if self.step(&app, input).await == Flow::Exit {
                self.flush(&app);
                app.sessions.remove(&self.row.id, self.token);

                return;
            }
        }
    }

    /// Whether `input` is use of the session, which puts off its reclaim and its eviction. Reads
    /// are not: a transcript page, a save, a stop with no turn to stop. A client that polls the
    /// transcript must not keep an idle agent alive.
    fn is_activity(&self, input: &Input) -> bool {
        match input {
            Input::Op(Some(Op::Transcript { .. } | Op::Save { .. })) => false,
            Input::Op(Some(Op::Stop { .. })) => self.turn.is_some(),
            Input::Op(_) | Input::Event(_) | Input::Inner(_) => true,
            _ => false,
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

    /// When a connected agent with nothing in flight is stopped for lack of use: no turn (so no
    /// steer waits on one), no permission request, no queued prompt, no start, no close. Only
    /// an agent that reported a resume token is stopped: without one (a generic ACP agent, or
    /// an engine that never sent it) a new agent could not resume, and the conversation would
    /// be lost.
    fn reclaim_at(&self) -> Option<Instant> {
        let resumable = self.transcript.resume_token.is_some() || self.row.resume_token.is_some();
        let quiet = resumable
            && matches!(self.link, Link::Up(_))
            && self.turn.is_none()
            && self.permissions.is_empty()
            && self.queue.is_empty()
            && self.waiting.is_none()
            && self.closing.is_none();

        quiet.then(|| self.active + self.timings.reclaim_ttl)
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
