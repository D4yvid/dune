// Adapted from moe (crates/moe-adapters/src/codex.rs), AGPL-3.0-only.
//! The running prompt: its `Done`, Codex's id for its turn, and whether it was stopped.
//!
//! Every method only changes state and hands back what to do; the caller sends requests and
//! runs callbacks after the lock drops.

use crate::Done;

pub(super) const BUSY: &str = "a turn is already running";

#[derive(Default)]
pub(super) struct Turn {
    done: Option<Done>,
    /// Codex's turn id, from the `turn/start` answer or `turn/started`.
    id: Option<String>,
    cancelled: bool,
    /// A `turn/interrupt` went out for this turn.
    interrupted: bool,
    /// A usage-limit error Codex announced: held until the turn completes. Shared with the
    /// exit path, which shows it when no completion comes.
    quota: Option<String>,
}

impl Turn {
    /// Takes `done` as the running prompt's; hands it back when a turn already runs.
    pub(super) fn begin(&mut self, done: Done) -> Result<(), Done> {
        if self.done.is_some() {
            return Err(done);
        }

        *self = Self {
            done: Some(done),
            quota: self.quota.take(),
            ..Self::default()
        };

        Ok(())
    }

    /// Holds a usage-limit error until the turn completes.
    pub(super) fn hold_quota(&mut self, message: String) {
        self.quota = Some(message);
    }

    /// The held usage-limit error, if any.
    pub(super) fn take_quota(&mut self) -> Option<String> {
        self.quota.take()
    }

    /// Codex named the prompt's turn; the id to interrupt when a cancel came before it.
    pub(super) fn started(&mut self, id: &str) -> Option<String> {
        self.done.as_ref()?;

        self.id = Some(id.to_owned());

        self.interrupt()
    }

    /// The prompt was stopped; the id to interrupt, unless Codex has not named it yet (then
    /// `started` interrupts it).
    pub(super) fn cancel(&mut self) -> Option<String> {
        self.done.as_ref()?;

        self.cancelled = true;

        self.interrupt()
    }

    fn interrupt(&mut self) -> Option<String> {
        if !self.cancelled || self.interrupted {
            return None;
        }

        let id = self.id.clone()?;

        self.interrupted = true;

        Some(id)
    }

    /// The turn a steer joins: the prompt's, once Codex named it and while it was not stopped.
    pub(super) fn steerable(&self) -> Option<String> {
        if self.done.is_none() || self.cancelled {
            return None;
        }

        self.id.clone()
    }

    /// `turn/completed` for turn `id`: the prompt's `Done` and whether it was stopped. Another
    /// turn's completion answers nobody.
    pub(super) fn complete(&mut self, id: Option<&str>) -> Option<(Done, bool)> {
        if let (Some(ours), Some(id)) = (self.id.as_deref(), id)
            && ours != id
        {
            return None;
        }

        let done = self.done.take()?;

        self.id = None;

        Some((done, self.cancelled))
    }

    /// A rejection that came before Codex named the turn: the prompt's `Done`, when one waits
    /// for a turn that has not started.
    pub(super) fn take_unstarted(&mut self) -> Option<Done> {
        if self.id.is_some() {
            return None;
        }

        self.done.take()
    }

    /// The turn ended without a completion (`turn/start` failed, or Codex exited).
    pub(super) fn take_failed(&mut self) -> Option<Done> {
        self.id = None;

        self.done.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running() -> Turn {
        let mut turn = Turn::default();

        assert!(turn.begin(Box::new(|_| {})).is_ok());

        turn
    }

    #[test]
    fn a_second_prompt_is_handed_back() {
        let mut turn = running();

        assert!(turn.begin(Box::new(|_| {})).is_err());
    }

    #[test]
    fn a_cancel_before_the_turn_id_interrupts_once_it_is_known() {
        let mut turn = running();

        assert_eq!(turn.cancel(), None);
        assert_eq!(turn.steerable(), None);
        assert_eq!(turn.started("t-1").as_deref(), Some("t-1"));
        assert_eq!(turn.started("t-1"), None, "interrupted once");
        assert_eq!(turn.cancel(), None);

        let (_, cancelled) = turn.complete(Some("t-1")).unwrap();

        assert!(cancelled);
    }

    #[test]
    fn a_steer_joins_only_the_named_running_turn() {
        let mut turn = running();

        assert_eq!(turn.steerable(), None);
        assert_eq!(turn.started("t-1"), None);
        assert_eq!(turn.steerable().as_deref(), Some("t-1"));
        assert!(turn.complete(Some("t-0")).is_none(), "another turn's end");
        assert!(turn.complete(Some("t-1")).is_some());
        assert_eq!(turn.steerable(), None);
        assert!(turn.take_failed().is_none());
    }

    #[test]
    fn only_a_turn_codex_has_not_named_is_rejected() {
        let mut turn = running();

        turn.started("t-1");

        assert!(turn.take_unstarted().is_none());
        assert!(turn.complete(Some("t-1")).is_some());

        let mut turn = running();

        assert!(turn.take_unstarted().is_some());
        assert!(turn.take_unstarted().is_none());
    }

    #[test]
    fn nothing_runs_without_a_prompt() {
        let mut turn = Turn::default();

        assert_eq!(turn.started("t-1"), None);
        assert_eq!(turn.cancel(), None);
        assert!(turn.complete(None).is_none());
    }
}
