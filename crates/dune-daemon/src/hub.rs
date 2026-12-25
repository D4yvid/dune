//! Event hub: assigns sequence numbers, keeps a bounded ring of recent
//! envelopes and fans events out to live subscribers, so a reconnecting
//! client can resume from the last sequence number it saw.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use dune_proto::{ENVELOPE_VERSION, Envelope, Event};
use tokio::sync::broadcast;

/// Default number of envelopes kept for resume.
pub const DEFAULT_RING: usize = 4096;

/// What a subscriber missed while it was away.
#[derive(Debug, PartialEq)]
pub enum Backlog {
    /// Every envelope after the requested sequence, in order.
    Replay(Vec<Envelope>),
    /// The requested sequence is outside the ring (too old or ahead of the
    /// head); the client must reload its state.
    Resync { head_seq: u64 },
}

/// Why the hub refused to publish.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HubError {
    #[error("sequence numbers are exhausted for this run")]
    Exhausted,
}

/// A subscription: the backlog to replay, then the live stream.
///
/// The receiver is created before the backlog is read, so no event falls
/// between them. Callers must drop live envelopes whose `seq` is less than
/// or equal to the last replayed one, as those may appear in both.
#[derive(Debug)]
pub struct Subscription {
    /// Head sequence at the moment of subscribing, read under the same lock.
    pub head_seq: u64,
    pub backlog: Backlog,
    pub live: broadcast::Receiver<Envelope>,
}

#[derive(Debug)]
struct State {
    /// Sequence number of the latest envelope, 0 if none.
    head: u64,
    ring: VecDeque<Envelope>,
}

#[derive(Debug)]
struct Inner {
    capacity: usize,
    run_id: String,
    state: Mutex<State>,
    tx: broadcast::Sender<Envelope>,
}

/// Cheaply cloneable handle to the shared hub.
#[derive(Debug, Clone)]
pub struct Hub {
    inner: Arc<Inner>,
}

impl Hub {
    /// Creates a hub keeping the last `capacity` envelopes (at least 1).
    /// `run_id` names this daemon run; sequence numbers restart with it.
    #[must_use]
    pub fn new(capacity: usize, run_id: String) -> Hub {
        let capacity = capacity.max(1);
        let (tx, _) = broadcast::channel(capacity);
        let state = State {
            head: 0,
            ring: VecDeque::with_capacity(capacity),
        };

        Hub {
            inner: Arc::new(Inner {
                capacity,
                run_id,
                state: Mutex::new(state),
                tx,
            }),
        }
    }

    /// Assigns the next sequence number, stores the envelope and broadcasts
    /// it, returning the number. Runs under the lock so sequence order equals
    /// broadcast order.
    ///
    /// Returns only the sequence so the envelope is cloned once (ring plus
    /// broadcast) instead of twice.
    ///
    /// # Errors
    ///
    /// [`HubError::Exhausted`] when `u64::MAX` sequence numbers have been
    /// handed out (not reachable in practice). Nothing is published then:
    /// handing out a duplicate or wrapped number would corrupt resume.
    pub fn publish(&self, event: Event) -> Result<u64, HubError> {
        let mut state = self.lock();
        let seq = state.head.checked_add(1).ok_or(HubError::Exhausted)?;
        let envelope = Envelope {
            v: ENVELOPE_VERSION,
            seq,
            ts: now_ms(),
            event,
        };

        state.head = seq;

        if state.ring.len() == self.inner.capacity {
            state.ring.pop_front();
        }

        state.ring.push_back(envelope.clone());
        // An error only means nobody is listening, which is fine.
        let _ = self.inner.tx.send(envelope);

        Ok(seq)
    }

    /// Sequence number of the latest published envelope, 0 if none.
    #[must_use]
    pub fn head_seq(&self) -> u64 {
        self.lock().head
    }

    /// Id of the daemon run this hub's sequence numbers belong to.
    #[must_use]
    pub fn run_id(&self) -> &str {
        &self.inner.run_id
    }

    /// Like [`Hub::subscribe`], but a resume point is only honoured when
    /// `resume_run` is this hub's run; any other (or none) resyncs, since its
    /// sequence numbers came from another run.
    #[must_use]
    pub fn resume(&self, resume_from: Option<u64>, resume_run: Option<&str>) -> Subscription {
        if resume_from.is_none() || resume_run == Some(self.run_id()) {
            return self.subscribe(resume_from);
        }

        let mut subscription = self.subscribe(None);

        subscription.backlog = Backlog::Resync {
            head_seq: subscription.head_seq,
        };
        subscription
    }

    /// Subscribes to live events and computes the backlog after
    /// `resume_from`, which must come from this run.
    #[must_use]
    pub fn subscribe(&self, resume_from: Option<u64>) -> Subscription {
        let state = self.lock();
        let live = self.inner.tx.subscribe();
        let head = state.head;
        let backlog = match resume_from {
            None => Backlog::Replay(Vec::new()),
            Some(seq) => replay_after(&state.ring, seq, head),
        };

        Subscription {
            head_seq: head,
            backlog,
            live,
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.inner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

fn replay_after(ring: &VecDeque<Envelope>, seq: u64, head: u64) -> Backlog {
    if seq > head {
        return Backlog::Resync { head_seq: head };
    }

    if seq == head {
        return Backlog::Replay(Vec::new());
    }

    // `seq < head` means the ring is not empty.
    let oldest = ring.front().map_or(head.saturating_add(1), |e| e.seq);

    if seq.saturating_add(1) < oldest {
        return Backlog::Resync { head_seq: head };
    }

    Backlog::Replay(ring.iter().filter(|e| e.seq > seq).cloned().collect())
}

pub(crate) fn now_ms() -> u64 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());

    u64::try_from(millis).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exhausted_sequence_is_an_error_and_publishes_nothing() {
        let hub = Hub::new(4, "run".into());

        hub.lock().head = u64::MAX - 1;

        assert_eq!(hub.publish(Event::Resync { head_seq: 0 }), Ok(u64::MAX));
        assert_eq!(
            hub.publish(Event::Resync { head_seq: 0 }),
            Err(HubError::Exhausted)
        );
        assert_eq!(hub.head_seq(), u64::MAX);
        assert_eq!(hub.lock().ring.len(), 1);
    }
}
