//! The global cap on open WebSocket sessions, and the shutdown signal that
//! closes them.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};

/// Cheaply cloneable handle to the session slots.
#[derive(Debug, Clone)]
pub(crate) struct Slots {
    semaphore: Arc<Semaphore>,
    total: u32,
    going_away: Arc<watch::Sender<bool>>,
}

impl Slots {
    /// Room for `total` sessions at once (at least 1).
    pub(crate) fn new(total: u32) -> Slots {
        let total = total.max(1);
        let permits = usize::try_from(total).unwrap_or(usize::MAX);
        let (going_away, _) = watch::channel(false);

        Slots {
            semaphore: Arc::new(Semaphore::new(permits)),
            total,
            going_away: Arc::new(going_away),
        }
    }

    /// A slot for one session, or `None` when every slot is taken. The slot
    /// is freed when the permit drops.
    pub(crate) fn try_take(&self) -> Option<OwnedSemaphorePermit> {
        Arc::clone(&self.semaphore).try_acquire_owned().ok()
    }

    /// Resolves once the server starts shutting down (at once if it already
    /// has).
    pub(crate) fn going_away(&self) -> watch::Receiver<bool> {
        self.going_away.subscribe()
    }

    /// Tells every session to close.
    pub(crate) fn go_away(&self) {
        self.going_away.send_replace(true);
    }

    /// Waits until every session has ended, or `limit` has passed.
    pub(crate) async fn drain(&self, limit: Duration) {
        let all = Arc::clone(&self.semaphore).acquire_many_owned(self.total);

        if tokio::time::timeout(limit, all).await.is_err() {
            tracing::warn!("shutting down with WebSocket sessions still open");
        }
    }
}

/// Tells sessions to close when dropped, so they end with the server even
/// when its future is dropped instead of shut down.
pub(crate) struct GoAwayOnDrop(pub Slots);

impl Drop for GoAwayOnDrop {
    fn drop(&mut self) {
        self.0.go_away();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_run_out_and_come_back() {
        let slots = Slots::new(1);
        let taken = slots.try_take();

        assert!(taken.is_some());
        assert!(slots.try_take().is_none());

        drop(taken);

        assert!(slots.try_take().is_some());
    }

    #[test]
    fn going_away_is_seen_by_later_subscribers() {
        let slots = Slots::new(1);

        slots.go_away();

        assert!(*slots.going_away().borrow());
    }
}
