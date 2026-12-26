//! The session manager: one task per live session.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use dune_core::quota::WAKE_GRACE_SECS;
use dune_proto::ErrorCode;
use tokio::sync::{mpsc, oneshot};

use super::connect::Cancel;
use super::delete_mark::Deleting;
use super::merge_mark::MERGING;
use super::revive;
pub(crate) use super::routes::handle;
use super::session::{Actor, Op, Seed};
use super::starts::{Start, Starts};
use crate::server::{Failure, SharedState};

/// Why a session being deleted refuses a prompt or a re-attach.
pub(super) const DELETING: &str = "the session is being deleted";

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
    /// How long after its reset a sleeping account waits before its sessions wake (the quota
    /// rarely resets to the second).
    pub wake_grace: Duration,
}

impl Default for SessionTimings {
    fn default() -> Self {
        Self {
            idle_ttl: IDLE_TTL,
            reclaim_ttl: RECLAIM_TTL,
            close_wait: Duration::from_secs(10),
            flush: Duration::from_millis(50),
            cancel_grace: Duration::from_secs(10),
            wake_grace: Duration::from_secs(u64::try_from(WAKE_GRACE_SECS).unwrap_or(60)),
        }
    }
}

/// The tasks of the live sessions, by session id.
pub struct SessionManager {
    live: Mutex<HashMap<String, Entry>>,
    tokens: AtomicU64,
    timings: SessionTimings,
    /// Sessions being deleted: none gets a task, a prompt, a re-attach or a merge meanwhile.
    deleting: Mutex<HashSet<String>>,
    /// Sessions being merged: one merge at a time, and no delete meanwhile. Taken after
    /// `deleting` when both are (`live`, then `deleting`, then `merging`).
    pub(super) merging: Mutex<HashSet<String>>,
    pub(super) starts: Starts,
}

impl SessionManager {
    #[must_use]
    pub fn new(timings: SessionTimings) -> Self {
        Self {
            live: Mutex::default(),
            tokens: AtomicU64::new(0),
            timings,
            deleting: Mutex::default(),
            merging: Mutex::default(),
            starts: Starts::default(),
        }
    }

    pub(super) fn marked(&self) -> std::sync::MutexGuard<'_, HashSet<String>> {
        self.deleting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Marks `id` as being deleted; refused (with the reason) while a delete or a merge of it
    /// runs.
    pub(super) fn begin_delete(&self, id: &str) -> Result<Deleting<'_>, &'static str> {
        // The `live` lock first, as in `admit`: a task created before the mark is in the map by
        // now, and none is created after it.
        let _live = self.live();

        // Marked implies flagged: a start in flight, even one whose task has gone, cleans up
        // everything it makes. The mark is held while it is raised, so the two are one step
        // (no path takes the starts lock and then the mark).
        let mut marks = self.marked();

        if self.merges().contains(id) {
            return Err(MERGING);
        }

        if !marks.insert(id.to_owned()) {
            return Err(DELETING);
        }

        Ok(Deleting::new(self, id, self.starts.raise_delete(id)))
    }

    /// Registers a start of `id`'s agent (see [`Starts`]).
    pub(super) fn begin_start(&self, id: &str) -> Start {
        self.starts.begin(id)
    }

    /// Cancels the start of `id` in flight, whichever task began it.
    pub(super) fn cancel_start(&self, id: &str, cancel: Cancel) {
        self.starts.cancel(id, cancel);
    }

    pub(super) fn is_deleting(&self, id: &str) -> bool {
        self.marked().contains(id)
    }

    /// The refusal of anything that would bring a session being deleted back.
    fn refuse_deleting(&self, id: &str) -> Result<(), Failure> {
        if self.marked().contains(id) {
            return Err(Failure::new(ErrorCode::Conflict, DELETING));
        }

        Ok(())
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

    /// The task of `seed`'s session: the running one, or a new one started from `seed`. A
    /// session being deleted gets none, unless `bypass` (the delete's own close).
    pub(super) fn adopt(
        &self,
        app: &SharedState,
        seed: Seed,
        bypass: bool,
    ) -> Result<Ops, Failure> {
        let id = seed.row.id.clone();

        self.admit(&id, bypass, |token| Actor::spawn(app, seed, token))
    }

    /// The running task of `id`, else the one `start` makes (given its token). The check of the
    /// delete mark and the insertion happen under the `live` lock, so no task is created for a
    /// session once its delete has marked it.
    pub(super) fn admit(
        &self,
        id: &str,
        bypass: bool,
        start: impl FnOnce(u64) -> Ops,
    ) -> Result<Ops, Failure> {
        let mut live = self.live();

        if let Some(entry) = live.get(id) {
            return Ok(entry.ops.clone());
        }

        if !bypass {
            self.refuse_deleting(id)?;
        }

        let token = self.tokens.fetch_add(1, Ordering::Relaxed);
        let ops = start(token);

        live.insert(
            id.to_owned(),
            Entry {
                token,
                ops: ops.clone(),
            },
        );

        Ok(ops)
    }

    /// The task of the stored session `id`: the running one, or one loaded from the store (which
    /// re-attaches to the session's holder when it still listens).
    pub(super) async fn revive(&self, app: &SharedState, id: &str) -> Result<Ops, Failure> {
        self.refuse_deleting(id)?;

        self.task(app, id, false).await
    }

    /// [`SessionManager::revive`] for the delete itself, which closes the session first.
    pub(super) async fn task(
        &self,
        app: &SharedState,
        id: &str,
        bypass: bool,
    ) -> Result<Ops, Failure> {
        match self.lookup(id) {
            Some(ops) => Ok(ops),
            None => self.adopt(app, revive::load(app, id).await?, bypass),
        }
    }

    pub(super) fn is_live(&self, id: &str) -> bool {
        self.live().contains_key(id)
    }

    /// Starts the task of `seed`'s session and has it bring its agent up (which sends the
    /// queued prompts); nobody waits for the answer.
    pub(super) fn kick(&self, app: &SharedState, seed: Seed) {
        let (reply, _) = oneshot::channel();

        if let Ok(ops) = self.adopt(app, seed, false) {
            let _ = ops.send(Op::Prompt { text: None, reply });
        }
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
