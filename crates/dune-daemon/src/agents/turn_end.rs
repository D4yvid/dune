//! The end of a turn: the single point where a turn ends while the session goes on.

use dune_proto::model::session::SessionState;
use serde_json::Value;

use super::queue::queued;
use super::session::Actor;
use crate::server::SharedState;

impl Actor {
    /// Ends the running turn with the prompt response `result`, then sends the next queued
    /// prompt. The single point where a turn ends while the session goes on.
    pub(super) async fn end_turn(&mut self, app: &SharedState, result: &Value) {
        if !self.settle_turn(result) {
            return;
        }

        self.save(app, false).await;

        // A usage limit puts the account to sleep: no idle state, no next prompt.
        if self.after_turn(app, result).await {
            return;
        }

        self.set_state(app, SessionState::Idle, None).await;
        self.pump(app).await;
    }

    /// Ends the running turn in the transcript with `result` (its `TurnEnd`, its tools settled);
    /// `false` without a running turn.
    pub(super) fn settle_turn(&mut self, result: &Value) -> bool {
        let Some(turn) = self.turn.take() else {
            return false;
        };

        let secs = u32::try_from(turn.started.elapsed().as_secs()).unwrap_or(u32::MAX);
        let changes = self.transcript.end_turn(result, secs);

        self.changed(&changes);
        self.permissions.clear();
        // A steer of this turn that the agent never took is still waiting: it is queued.
        for index in turn.steers {
            if let Some(entry) = queued(&self.transcript.items, index) {
                self.queue.push(entry);
            }
        }

        true
    }
}
