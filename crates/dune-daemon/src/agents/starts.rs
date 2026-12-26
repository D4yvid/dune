//! The starts in flight, by session. A start (a holder being made, then an agent opened) can
//! outlive the session task that began it: a close gives up waiting at `close_wait` and the
//! task exits. Without a record of it, a late settle would clean up with the old task's idea of
//! what was wanted, and a new start for the same session would run beside it.
//!
//! - The cancel state is shared per session, so a delete that follows a close still reaches the
//!   start in flight (`Cancel::Delete`, which a later `Cancel::Close` never lowers).
//! - A new start for a session waits for the earlier one to settle before it makes a holder, so
//!   the earlier one's cleanup never touches the holder the new start made. The wait is bounded
//!   by what a start itself is bounded by (the spawner's limits).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::watch;

use super::connect::{Cancel, CancelFlag};

struct Slot {
    token: u64,
    cancel: CancelFlag,
    settled: watch::Receiver<bool>,
}

type Slots = Arc<Mutex<HashMap<String, Slot>>>;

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

/// One start; dropping it marks it settled.
pub(super) struct Start {
    pub cancel: CancelFlag,
    previous: Option<watch::Receiver<bool>>,
    settled: watch::Sender<bool>,
    slots: Slots,
    id: String,
    token: u64,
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
        let slot = Slot {
            token,
            cancel: cancel.clone(),
            settled: receiver,
        };
        let previous = lock(&self.slots)
            .insert(id.to_owned(), slot)
            .map(|slot| slot.settled);

        Start {
            cancel,
            previous,
            settled,
            slots: Arc::clone(&self.slots),
            id: id.to_owned(),
            token,
        }
    }

    /// Tells the start of `id` in flight, if any, why it is cancelled.
    pub fn cancel(&self, id: &str, cancel: Cancel) {
        if let Some(slot) = lock(&self.slots).get(id) {
            slot.cancel.raise(cancel);
        }
    }
}

impl Start {
    /// Waits for the earlier start of the session to settle.
    pub async fn after_previous(&mut self) {
        if let Some(previous) = self.previous.as_mut() {
            // A sender that is gone has settled as well.
            let _ = previous.wait_for(|done| *done).await;
        }
    }
}

impl Drop for Start {
    fn drop(&mut self) {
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
