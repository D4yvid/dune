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

struct Slot {
    token: u64,
    cancel: CancelFlag,
    settled: watch::Receiver<bool>,
    /// The starts before this one that have not settled yet: a delete reaches them too.
    earlier: Vec<(CancelFlag, watch::Receiver<bool>)>,
}

type Slots = Arc<Mutex<HashMap<String, Slot>>>;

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
    /// Waits for the earlier start of the session to settle, for at most `within`. A start that
    /// gives up still settles only after the earlier one has (see [`Drop`]).
    pub async fn after_previous(&mut self, within: Duration) -> Result<(), Stuck> {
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

        // The earlier start still runs: this one settles when it does, bounded by its limits.
        runtime.spawn(async move {
            let _ = earlier.wait_for(|done| *done).await;

            finish.run();
        });
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;

    use super::*;

    const LONG: Duration = Duration::from_secs(3600);

    #[tokio::test]
    async fn a_start_waits_for_the_one_before_it_and_cancels_reach_the_latest() {
        let starts = Starts::default();
        let first = starts.begin("s");
        let mut second = starts.begin("s");

        assert!(second.after_previous(LONG).now_or_never().is_none());

        // A close raised after the second began reaches the second only; a delete reaches both
        // and is not lowered.
        starts.cancel("s", Cancel::Close);

        assert_eq!(second.cancel.get(), Cancel::Close);
        assert_eq!(first.cancel.get(), Cancel::No);

        starts.cancel("s", Cancel::Delete);
        starts.cancel("s", Cancel::Close);

        assert_eq!(second.cancel.get(), Cancel::Delete);
        assert_eq!(first.cancel.get(), Cancel::Delete);

        // The first settling does not remove the second's slot.
        drop(first);

        assert!(matches!(
            second.after_previous(LONG).now_or_never(),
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
        let starts = Starts::default();
        let hung = starts.begin("s");
        let mut next = starts.begin("s");

        assert!(next.after_previous(Duration::from_secs(2)).await.is_err());

        drop(hung);
    }

    #[tokio::test(start_paused = true)]
    async fn a_start_that_gives_up_does_not_break_the_chain() {
        let starts = Starts::default();
        let first = starts.begin("s");
        let mut second = starts.begin("s");

        assert!(second.after_previous(Duration::from_secs(2)).await.is_err());
        drop(second);

        // The first still runs: the third waits for it, and a delete still reaches it.
        let mut third = starts.begin("s");

        assert!(third.after_previous(LONG).now_or_never().is_none());
        assert!(starts.raise_delete("s").is_some());

        starts.cancel("s", Cancel::Delete);

        assert_eq!(first.cancel.get(), Cancel::Delete);

        drop(first);

        assert!(third.after_previous(LONG).await.is_ok());
    }
}
