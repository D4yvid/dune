//! Coalescing a session's item events: changed items are published at most once per interval,
//! each with its latest state, in index order.

use std::collections::BTreeSet;
use std::time::Duration;

use dune_core::transcript::Changes;
use tokio::time::Instant;

pub(super) struct Outbox {
    pending: BTreeSet<usize>,
    due: Option<Instant>,
    every: Duration,
}

impl Outbox {
    pub(super) fn new(every: Duration) -> Self {
        Self {
            pending: BTreeSet::new(),
            due: None,
            every,
        }
    }

    /// Notes changed items; the first change since the last flush starts the interval.
    pub(super) fn add(&mut self, changes: &Changes) {
        if changes.is_empty() {
            return;
        }

        self.pending.extend(changes.iter().copied());
        self.due.get_or_insert_with(|| Instant::now() + self.every);
    }

    /// When the gathered changes are due.
    pub(super) fn due(&self) -> Option<Instant> {
        self.due
    }

    /// The changed items, in index order; the outbox is empty after.
    pub(super) fn take(&mut self) -> Vec<usize> {
        self.due = None;

        std::mem::take(&mut self.pending).into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn changes_gather_until_the_interval_ends_and_leave_in_index_order() {
        let mut outbox = Outbox::new(Duration::from_millis(50));

        assert_eq!(outbox.due(), None);

        outbox.add(&vec![3, 1]);

        let due = outbox.due().unwrap();

        assert_eq!(due, Instant::now() + Duration::from_millis(50));

        tokio::time::advance(Duration::from_millis(20)).await;
        outbox.add(&vec![1, 2, 3]);

        assert_eq!(
            outbox.due(),
            Some(due),
            "later changes do not push the flush back"
        );
        assert_eq!(outbox.take(), [1, 2, 3]);
        assert_eq!(outbox.due(), None);
        assert!(outbox.take().is_empty());

        outbox.add(&Vec::new());

        assert_eq!(outbox.due(), None);
    }
}
