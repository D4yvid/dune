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
use std::time::Duration;

use tokio::sync::watch;

use super::connect::{Cancel, CancelFlag};

struct Slot {
    token: u64,
    cancel: CancelFlag,
    settled: watch::Receiver<bool>,
}

type Slots = Arc<Mutex<HashMap<String, Slot>>>;

/// The longest a start waits for the earlier start of its session: more than a start itself
/// can take (a holder start, an attach and an open), so only a hung spawner reaches it.
const PREVIOUS_LIMIT: Duration = Duration::from_secs(300);

/// The earlier start of the session did not settle in time.
#[derive(Debug, thiserror::Error)]
#[error("the earlier start of this session did not finish; try again later")]
pub(super) struct Stuck;

/// What a delete raised on the start in flight, to undo if the delete fails.
#[derive(Clone, Copy, Debug)]
pub(super) struct Raised {
    token: u64,
    was: Cancel,
}

/// The registry; one per session manager.
#[derive(Debug)]
pub(super) struct Starts {
    slots: Slots,
    tokens: AtomicU64,
    wait: Duration,
}

impl Default for Starts {
    fn default() -> Self {
        Self::with_wait(PREVIOUS_LIMIT)
    }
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
    wait: Duration,
    slots: Slots,
    id: String,
    token: u64,
}

fn lock(slots: &Slots) -> std::sync::MutexGuard<'_, HashMap<String, Slot>> {
    slots.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Starts {
    pub fn with_wait(wait: Duration) -> Self {
        Self {
            slots: Slots::default(),
            tokens: AtomicU64::default(),
            wait,
        }
    }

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
            wait: self.wait,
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

    /// Flags the start of `id` in flight for deletion; what to undo, if there is one.
    pub fn raise_delete(&self, id: &str) -> Option<Raised> {
        let slots = lock(&self.slots);
        let slot = slots.get(id)?;

        Some(Raised {
            token: slot.token,
            was: slot.cancel.raise(Cancel::Delete),
        })
    }

    /// Puts back what [`Starts::raise_delete`] raised, if that start is still the one in flight.
    pub fn undo(&self, id: &str, raised: Raised) {
        if let Some(slot) = lock(&self.slots)
            .get(id)
            .filter(|slot| slot.token == raised.token)
        {
            slot.cancel.replace(Cancel::Delete, raised.was);
        }
    }
}

impl Start {
    /// Waits for the earlier start of the session to settle, for a bounded time.
    pub async fn after_previous(&mut self) -> Result<(), Stuck> {
        let Some(previous) = self.previous.as_mut() else {
            return Ok(());
        };

        // A sender that is gone has settled as well.
        tokio::time::timeout(self.wait, previous.wait_for(|done| *done))
            .await
            .map(drop)
            .map_err(|_| Stuck)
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

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;

    use super::*;

    #[tokio::test]
    async fn a_start_waits_for_the_one_before_it_and_cancels_reach_the_latest() {
        let starts = Starts::default();
        let first = starts.begin("s");
        let mut second = starts.begin("s");

        assert!(second.after_previous().now_or_never().is_none());

        // A cancel raised after the second began reaches the second; a delete is not lowered.
        starts.cancel("s", Cancel::Delete);
        starts.cancel("s", Cancel::Close);

        assert_eq!(second.cancel.get(), Cancel::Delete);
        assert_eq!(first.cancel.get(), Cancel::No);

        // The first settling does not remove the second's slot.
        drop(first);

        assert!(matches!(
            second.after_previous().now_or_never(),
            Some(Ok(()))
        ));

        starts.cancel("s", Cancel::Close);

        assert_eq!(second.cancel.get(), Cancel::Delete);
        assert!(starts.raise_delete("s").is_some());

        drop(second);

        assert!(starts.raise_delete("s").is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn a_start_does_not_wait_forever_for_one_that_hangs() {
        let starts = Starts::with_wait(Duration::from_secs(2));
        let hung = starts.begin("s");
        let mut next = starts.begin("s");

        assert!(next.after_previous().await.is_err());

        drop(hung);
    }
}
