//! The starts in flight, by session. A start (a holder being made, then an agent opened) can
//! outlive the session task that began it: a close gives up waiting at `close_wait` and the
//! task exits. Without a record of it, a late settle would clean up with the old task's idea of
//! what was wanted, and a new start for the same session would run beside it.
//!
//! - The cancel state is shared per session, so a delete that follows a close still reaches the
//!   start in flight (`Cancel::Delete`, which a later `Cancel::Close` never lowers).
//! - A new start for a session waits for the earlier one to settle before it makes a holder, so
//!   the earlier one's cleanup never touches the holder the new start made. The wait is bounded
//!   by what a start and its cleanup can take (derived from the spawner's limits).
//! - The chain is never broken. A start that gives up waiting stays registered until the one it
//!   waited for has settled (it takes that one's cancel flag meanwhile, so a delete still reaches
//!   it), so the next start waits for it as well.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::watch;

use super::connect::{Cancel, CancelFlag};
use super::spawner::{DEFAULT_DELETE_LIMIT, DEFAULT_SPAWN_LIMIT, start_limit_from};

struct Slot {
    token: u64,
    cancel: CancelFlag,
    settled: watch::Receiver<bool>,
    /// The starts before this one that have not settled yet: a delete reaches them too.
    earlier: Vec<(CancelFlag, watch::Receiver<bool>)>,
}

type Slots = Arc<Mutex<HashMap<String, Slot>>>;

/// The cap on the wait of a start dropped before it ever waited itself: what the launcher
/// allows a start (the longest of the spawners).
const DEFAULT_CAP: Duration = start_limit_from(DEFAULT_SPAWN_LIMIT, DEFAULT_DELETE_LIMIT);

/// The earlier start of the session did not settle in time.
#[derive(Debug, thiserror::Error)]
#[error("the earlier start of this session did not finish; try again later")]
pub(super) struct Stuck;

/// What a delete raised on the starts in flight, to undo if the delete fails.
#[derive(Clone, Debug)]
pub(super) struct Raised {
    was: Vec<(CancelFlag, Cancel)>,
}

/// The registry; one per session manager.
#[derive(Debug, Default)]
pub(super) struct Starts {
    slots: Slots,
    tokens: AtomicU64,
}

impl std::fmt::Debug for Slot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Slot").field("token", &self.token).finish()
    }
}

/// How a start leaves the registry: its slot goes and its settled signal is sent.
struct Finish {
    slots: Slots,
    id: String,
    token: u64,
    settled: watch::Sender<bool>,
}

impl Finish {
    fn run(self) {
        let mut slots = lock(&self.slots);

        if slots
            .get(&self.id)
            .is_some_and(|slot| slot.token == self.token)
        {
            slots.remove(&self.id);
        }

        self.settled.send_replace(true);
    }
}

/// One start; dropping it marks it settled (once the start before it has settled too).
pub(super) struct Start {
    pub cancel: CancelFlag,
    /// The settled signal of the start before this one.
    previous: Option<watch::Receiver<bool>>,
    finish: Option<Finish>,
    /// How long a drop waits for the earlier start, at most (set by `after_previous`).
    cap: Duration,
}

fn lock(slots: &Slots) -> std::sync::MutexGuard<'_, HashMap<String, Slot>> {
    slots.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Starts {
    /// Registers a start of `id`, after the one in flight, if any.
    pub fn begin(&self, id: &str) -> Start {
        let token = self.tokens.fetch_add(1, Ordering::Relaxed);
        let (settled, receiver) = watch::channel(false);
        let cancel = CancelFlag::default();
        let mut slot = Slot {
            token,
            cancel: cancel.clone(),
            settled: receiver,
            earlier: Vec::new(),
        };
        let mut slots = lock(&self.slots);
        let previous = slots.get(id).map(|old| old.settled.clone());

        if let Some(old) = slots.get(id) {
            slot.earlier = old.earlier.clone();
            slot.earlier.push((old.cancel.clone(), old.settled.clone()));
            slot.earlier.retain(|(_, settled)| !*settled.borrow());
        }

        slots.insert(id.to_owned(), slot);
        drop(slots);

        Start {
            cancel,
            previous,
            finish: Some(Finish {
                slots: Arc::clone(&self.slots),
                id: id.to_owned(),
                token,
                settled,
            }),
            cap: DEFAULT_CAP,
        }
    }

    /// Tells the start of `id` in flight, if any, why it is cancelled.
    pub fn cancel(&self, id: &str, cancel: Cancel) {
        if let Some(slot) = lock(&self.slots).get(id) {
            slot.cancel.raise(cancel);

            if cancel == Cancel::Delete {
                slot.reach_earlier();
            }
        }
    }

    /// Flags the start of `id` in flight for deletion; what to undo, if there is one.
    pub fn raise_delete(&self, id: &str) -> Option<Raised> {
        let slots = lock(&self.slots);
        let slot = slots.get(id)?;

        let mut was = vec![(slot.cancel.clone(), slot.cancel.raise(Cancel::Delete))];

        was.extend(
            slot.earlier
                .iter()
                .map(|(cancel, _)| (cancel.clone(), cancel.raise(Cancel::Delete))),
        );

        Some(Raised { was })
    }

    /// Puts back what [`Starts::raise_delete`] raised, on the very flags it raised.
    pub fn undo(&self, raised: Raised) {
        for (cancel, was) in raised.was {
            cancel.replace(Cancel::Delete, was);
        }
    }
}

impl Slot {
    fn reach_earlier(&self) {
        for (cancel, _) in &self.earlier {
            cancel.raise(Cancel::Delete);
        }
    }
}

impl Start {
    /// Whether the earlier start of the session has not settled yet.
    pub fn is_waiting(&self) -> bool {
        self.previous
            .as_ref()
            .is_some_and(|settled| !*settled.borrow())
    }

    /// Waits for the earlier start of the session to settle, for at most `within`. A start that
    /// gives up still settles only after the earlier one has (see [`Drop`]).
    pub async fn after_previous(&mut self, within: Duration) -> Result<(), Stuck> {
        self.cap = within;

        let Some(settled) = self.previous.as_mut() else {
            return Ok(());
        };

        // A sender that is gone has settled as well.
        tokio::time::timeout(within, settled.wait_for(|done| *done))
            .await
            .map(drop)
            .map_err(|_| Stuck)
    }
}

impl Drop for Start {
    fn drop(&mut self) {
        let Some(finish) = self.finish.take() else {
            return;
        };
        let unsettled = self.previous.take().filter(|settled| !*settled.borrow());

        let (Some(mut earlier), Ok(runtime)) = (unsettled, tokio::runtime::Handle::try_current())
        else {
            return finish.run();
        };

        // The earlier start still runs: this one settles when it does, but not later than `cap`
        // (the limits of a start), so a hung spawner cannot pile up waiters.
        let cap = self.cap;

        runtime.spawn(async move {
            let waited = tokio::time::timeout(cap, earlier.wait_for(|done| *done)).await;

            if waited.is_err() {
                tracing::warn!(session = %finish.id, "an earlier start never settled; going on");
            }

            finish.run();
        });
    }
}

#[cfg(test)]
mod tests;
