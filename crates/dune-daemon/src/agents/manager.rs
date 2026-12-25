//! The session manager: one task per live session.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use dune_proto::ErrorCode;
use tokio::sync::{mpsc, oneshot};

use super::revive;
pub(crate) use super::routes::handle;
use super::session::{Actor, Op, Seed};
use crate::server::{Failure, SharedState};

/// How often a command looks for its session's task again after the task ended under it.
pub(super) const ATTEMPTS: usize = 3;
/// How long a stopping server waits for its session tasks' last saves.
const SAVE_LIMIT: Duration = Duration::from_secs(3);
/// A task with no agent connection and nothing to do ends after this much quiet.
pub const IDLE_TTL: Duration = Duration::from_secs(15 * 60);
/// A connected agent with nothing to do, and a resume token, is stopped after this much quiet.
pub const RECLAIM_TTL: Duration = Duration::from_secs(30 * 60);

pub(super) type Ops = mpsc::UnboundedSender<Op>;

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
    /// A connected agent with nothing in flight (no turn, no permission request, no queued
    /// prompt) that reported a resume token is stopped after this much quiet; its holder goes,
    /// and the next prompt resumes the agent from that token. One without a token is kept.
    pub reclaim_ttl: Duration,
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
            idle_ttl: IDLE_TTL,
            reclaim_ttl: RECLAIM_TTL,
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

    pub(super) fn lookup(&self, id: &str) -> Option<Ops> {
        self.live().get(id).map(|entry| entry.ops.clone())
    }

    /// The task of `seed`'s session: the running one, or a new one started from `seed`.
    pub(super) fn adopt(&self, app: &SharedState, seed: Seed) -> Ops {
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
            None => Ok(self.adopt(app, revive::load(app, id).await?)),
        }
    }

    pub(super) fn is_live(&self, id: &str) -> bool {
        self.live().contains_key(id)
    }

    /// Starts the task of `seed`'s session and has it bring its agent up (which sends the
    /// queued prompts); nobody waits for the answer.
    pub(super) fn kick(&self, app: &SharedState, seed: Seed) {
        let (reply, _) = oneshot::channel();

        let _ = self.adopt(app, seed).send(Op::Prompt { text: None, reply });
    }

    /// Has every live session task save what it can; for a server that stops. Waits at most a
    /// few seconds.
    pub async fn save_all(&self) {
        let ops: Vec<Ops> = self
            .live()
            .values()
            .map(|entry| entry.ops.clone())
            .collect();
        // Every task gets its op first, so they all save at once.
        let answers: Vec<_> = ops
            .iter()
            .filter_map(|ops| {
                let (reply, answer) = oneshot::channel();

                ops.send(Op::Save { reply }).ok().map(|()| answer)
            })
            .collect();
        let all = async {
            for answer in answers {
                let _ = answer.await;
            }
        };

        if tokio::time::timeout(SAVE_LIMIT, all).await.is_err() {
            tracing::warn!("some sessions did not save before the server stopped");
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

pub(super) fn bad(message: &str) -> Failure {
    Failure::new(ErrorCode::BadRequest, message)
}
