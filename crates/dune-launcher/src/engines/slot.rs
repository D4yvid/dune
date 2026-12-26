//! The one-at-a-time slot of engine operations: a try-claim guard, never a lock held across an
//! await.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether an engine operation runs. Clones share the flag.
#[derive(Clone, Debug, Default)]
pub struct EngineSlot(Arc<AtomicBool>);

/// Holds the slot; the slot frees when it drops.
#[derive(Debug)]
pub struct SlotGuard(Arc<AtomicBool>);

impl EngineSlot {
    /// Takes the slot, or `None` while another operation holds it.
    pub fn try_claim(&self) -> Option<SlotGuard> {
        self.0
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| SlotGuard(Arc::clone(&self.0)))
    }
}

impl Drop for SlotGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slot_is_taken_until_its_guard_drops() {
        let slot = EngineSlot::default();
        let guard = slot.try_claim();

        assert!(guard.is_some());
        assert!(slot.clone().try_claim().is_none());

        drop(guard);

        assert!(slot.try_claim().is_some());
    }
}
