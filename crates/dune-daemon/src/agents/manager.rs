//! The session manager: one task per live session, and the session commands that reach them.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use dune_proto::{Command, ErrorCode, Reply};
use tokio::sync::{mpsc, oneshot};

use super::session::{Actor, Answer, Op, Seed};
use super::{reattach, seed};
use crate::server::{Failure, SharedState};

/// How often a command looks for its session's task again after the task ended under it.
const ATTEMPTS: usize = 3;

type Ops = mpsc::UnboundedSender<Op>;

struct Entry {
    token: u64,
    ops: Ops,
}

/// How long session tasks wait for things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionTimings {
    /// A task with no agent connection and nothing to do ends after this much quiet; the next
    /// command loads the session from the store again.
    pub idle_ttl: Duration,
    /// How long a closed session's agent gets to exit after the kill, before its holder is
    /// stopped through the spawner.
    pub close_wait: Duration,
    /// Item changes are published at most this often per item.
    pub flush: Duration,
    /// How long a stopped turn waits for the agent's answer to `session/cancel` before the
    /// session ends the turn itself.
    pub cancel_grace: Duration,
}

impl Default for SessionTimings {
    fn default() -> Self {
        Self {
            idle_ttl: Duration::from_secs(15 * 60),
            close_wait: Duration::from_secs(10),
            flush: Duration::from_millis(50),
            cancel_grace: Duration::from_secs(10),
        }
    }
}

/// The tasks of the live sessions, by session id.
pub struct SessionManager {
    live: Mutex<HashMap<String, Entry>>,
    tokens: AtomicU64,
    timings: SessionTimings,
}

impl SessionManager {
    #[must_use]
    pub fn new(timings: SessionTimings) -> Self {
        Self {
            live: Mutex::default(),
            tokens: AtomicU64::new(0),
            timings,
        }
    }

    pub(crate) fn timings(&self) -> SessionTimings {
        self.timings
    }

    /// The ids of the sessions whose task runs, sorted.
    #[must_use]
    pub fn live_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.live().keys().cloned().collect();

        ids.sort();

        ids
    }

    fn live(&self) -> std::sync::MutexGuard<'_, HashMap<String, Entry>> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lookup(&self, id: &str) -> Option<Ops> {
        self.live().get(id).map(|entry| entry.ops.clone())
    }

    /// The task of `seed`'s session: the running one, or a new one started from `seed`.
    fn adopt(&self, app: &SharedState, seed: Seed) -> Ops {
        let mut live = self.live();

        if let Some(entry) = live.get(&seed.row.id) {
            return entry.ops.clone();
        }

        let token = self.tokens.fetch_add(1, Ordering::Relaxed);
        let id = seed.row.id.clone();
        let ops = Actor::spawn(app, seed, token);

        live.insert(
            id,
            Entry {
                token,
                ops: ops.clone(),
            },
        );

        ops
    }

    /// The task of the stored session `id`: the running one, or one loaded from the store (which
    /// re-attaches to the session's holder when it still listens).
    pub(super) async fn revive(&self, app: &SharedState, id: &str) -> Result<Ops, Failure> {
        match self.lookup(id) {
            Some(ops) => Ok(ops),
            None => Ok(self.adopt(app, reattach::load(app, id).await?)),
        }
    }

    /// Called by a task that ends; a newer task under the same id stays.
    pub(super) fn remove(&self, id: &str, token: u64) {
        let mut live = self.live();

        if live.get(id).is_some_and(|entry| entry.token == token) {
            live.remove(id);
        }
    }
}

/// Handles the session commands.
pub(crate) async fn handle(state: &SharedState, command: Command) -> Result<Reply, Failure> {
    match command {
        Command::SessionStart {
            profile_id,
            project_id,
            title,
            prompt,
        } => start(state, profile_id, project_id, title, prompt).await,
        Command::SessionPrompt { session_id, text } => {
            let op = |text: &str| {
                let text = Some(text.to_owned());

                move |reply| Op::Prompt { text, reply }
            };

            prompt(state, &session_id, &text, op).await
        }
        Command::SessionSteer { session_id, text } => {
            let op = |text: &str| {
                let text = text.to_owned();

                move |reply| Op::Steer { text, reply }
            };

            prompt(state, &session_id, &text, op).await
        }
        Command::SessionStop { session_id } => stop(state, &session_id).await,
        Command::SessionClose { session_id } => close(state, &session_id).await,
        Command::SessionTranscript {
            session_id,
            from,
            limit,
        } => transcript(state, &session_id, from, limit).await,
        Command::PermissionAnswer {
            session_id,
            request_id,
            option_id,
        } => {
            let op = |reply| Op::Answer {
                request_id: request_id.clone(),
                option_id: option_id.clone(),
                reply,
            };

            match ask_live(state, &session_id, op).await {
                Some(answered) => answered,
                None => Err(bad("no permission request with that id is waiting")),
            }
        }
        Command::SessionList { project_id } => seed::list(state, project_id).await,
        _ => Err(Failure::new(
            ErrorCode::NotAvailable,
            crate::server::NOT_YET,
        )),
    }
}

pub(super) fn bad(message: &str) -> Failure {
    Failure::new(ErrorCode::BadRequest, message)
}

async fn start(
    state: &SharedState,
    profile_id: String,
    project_id: Option<String>,
    title: Option<String>,
    prompt: Option<String>,
) -> Result<Reply, Failure> {
    let prompt = prompt.filter(|text| !text.trim().is_empty());
    let seed = seed::create(state, profile_id, project_id, title, prompt.as_deref()).await?;
    let ops = state.sessions.adopt(state, seed);

    send(&ops, |reply| Op::Prompt {
        text: prompt.clone(),
        reply,
    })
    .await
    .unwrap_or_else(|| Err(Failure::internal(&"the session task ended while starting")))
}

/// A prompt or a steer: `op` makes the op for the text, for each attempt.
async fn prompt<O: FnOnce(Answer) -> Op>(
    state: &SharedState,
    id: &str,
    text: &str,
    op: impl Fn(&str) -> O,
) -> Result<Reply, Failure> {
    if text.trim().is_empty() {
        return Err(bad("the prompt is empty"));
    }

    for _ in 0..ATTEMPTS {
        let ops = state.sessions.revive(state, id).await?;

        if let Some(answered) = send(&ops, op(text)).await {
            return answered;
        }
    }

    Err(Failure::internal(&"the session task kept ending"))
}

/// A session without a task runs no turn: its stop is a no-op.
async fn stop(state: &SharedState, id: &str) -> Result<Reply, Failure> {
    match ask_live(state, id, |reply| Op::Stop { reply }).await {
        Some(stopped) => stopped,
        None => seed::check(state, id).await.map(|()| Reply::Ok),
    }
}

async fn close(state: &SharedState, id: &str) -> Result<Reply, Failure> {
    match ask_live(state, id, |reply| Op::Close { reply }).await {
        Some(closed) => closed,
        None => seed::close_stored(state, id).await,
    }
}

async fn transcript(
    state: &SharedState,
    id: &str,
    from: u32,
    limit: u32,
) -> Result<Reply, Failure> {
    let op = |reply| Op::Transcript { from, limit, reply };

    match ask_live(state, id, op).await {
        Some(page) => page,
        None => seed::stored_transcript(state, id, from, limit).await,
    }
}

/// Asks the session's task, when it runs; `None` when there is none.
async fn ask_live(
    state: &SharedState,
    id: &str,
    op: impl FnOnce(Answer) -> Op,
) -> Option<Result<Reply, Failure>> {
    send(&state.sessions.lookup(id)?, op).await
}

/// Sends an op and waits for its answer; `None` when the task ended before answering.
async fn send(ops: &Ops, op: impl FnOnce(Answer) -> Op) -> Option<Result<Reply, Failure>> {
    let (reply, answer) = oneshot::channel();

    ops.send(op(reply)).ok()?;

    answer.await.ok()
}
