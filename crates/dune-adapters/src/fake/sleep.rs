//! The `sleep <secs>` turn: ticks on its own thread so the frame keeps reading steers and cancels.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::json;

use super::Inner;
use crate::{Done, locked};

impl Inner {
    /// Starts the sleeping turn on its own thread, so the frame keeps reading steers and cancels.
    pub(super) fn sleep(this: &Arc<Self>, secs: u64, done: Done) {
        locked(&this.turn).sleeping = true;

        // A failed spawn drops the closure, so `done` waits in a slot both sides can reach.
        let slot = Arc::new(Mutex::new(Some(done)));
        let turn = (Arc::clone(this), Arc::clone(&slot));
        let spawned = std::thread::Builder::new()
            .name("dune-fake-sleep".to_owned())
            .spawn(move || {
                let (inner, slot) = turn;
                let reason = inner.ticks(secs);

                let done = locked(&slot).take();

                if let Some(done) = done {
                    done(Ok(json!({"stopReason": reason})));
                }
            });

        let Err(error) = spawned else {
            return;
        };

        let done = locked(&slot).take();

        if let Some(done) = done {
            done(Err(format!("cannot start the turn: {error}")));
        }
    }

    fn ticks(&self, secs: u64) -> &'static str {
        for tick in 1..=secs {
            self.chunk(&format!("tick {tick}"));

            if !self.wait_a_second() {
                return "cancelled";
            }
        }

        "end_turn"
    }

    /// Waits one second, delivering steers as they come; `false` when the turn was cancelled.
    fn wait_a_second(&self) -> bool {
        let deadline = Instant::now() + Duration::from_secs(1);
        let mut turn = locked(&self.turn);

        loop {
            if turn.cancelled {
                return false;
            }

            while let Some((text, index)) = turn.steers.pop_front() {
                self.deliver_steer(&text, index);
            }

            let left = deadline.saturating_duration_since(Instant::now());

            if left.is_zero() {
                return true;
            }

            turn = self
                .wake
                .wait_timeout(turn, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    pub(super) fn deliver_steer(&self, text: &str, index: Option<u64>) {
        self.acp.update(
            &self.session,
            json!({"sessionUpdate": "_dune_steer_taken", "messageIndex": index}),
        );

        self.chunk(&format!("steered: {text}"));
    }
}
