// Adapted from moe (crates/moe-adapters/src/claude.rs), AGPL-3.0-only.
//! The state of the running prompt: its `Done`, the steers written but not yet taken, the
//! foreground shells and a result held for a late steer.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use serde_json::{Value, json};

use crate::{Done, locked};

const BUSY: &str = "a turn is already running";

#[derive(Default)]
pub(super) struct Turn {
    pub(super) done: Option<Done>,
    pub(super) cancelled: bool,
    /// Steers written but not yet echoed (`--replay-user-messages`), by uuid, with the message
    /// index dune sent each with. One still pending at `result` reached the CLI after the turn
    /// ended and runs as a turn of its own.
    pub(super) steers: HashMap<String, Option<u64>>,
    /// Ids of the Bash tasks running in the foreground (`task_started` `local_bash`, not yet
    /// backgrounded or ended): a steer moves them to the background first.
    pub(super) fg_bash: HashSet<String>,
    /// The prompt response, held while a steer is pending.
    pub(super) result: Option<Value>,
    /// The uuid of the running prompt's user line.
    pub(super) prompt: Option<String>,
    /// The CLI echoed that line: it took the prompt in, and the next `result` answers it. A
    /// `result` before the echo ends a turn Claude started on its own.
    pub(super) taken: bool,
    /// Claude runs a turn with no prompt of dune's (a background task ended between turns),
    /// until that turn's prompt-less `result`.
    pub(super) awake: bool,
}

/// What a user line the CLI echoed was.
#[derive(Debug, PartialEq)]
pub(super) enum Echo {
    /// A steer, with the message index dune sent it with.
    Steer(Option<u64>),
    /// The running prompt.
    Prompt,
    Other,
}

impl Turn {
    /// Takes `done` as the running prompt's; hands it back when a turn already runs.
    /// Takes `done` as the running prompt's, whose line carries `uuid`; hands it back when a
    /// turn already runs.
    pub(super) fn begin(&mut self, done: Done, uuid: &str) -> Result<(), (Done, &'static str)> {
        if self.done.is_some() {
            return Err((done, BUSY));
        }

        self.done = Some(done);
        self.cancelled = false;
        self.result = None;
        self.prompt = Some(uuid.to_owned());
        self.taken = false;

        Ok(())
    }

    /// Whether a steer can join: the prompt's own turn runs and was not cancelled.
    pub(super) fn steerable(&self) -> bool {
        self.done.is_some() && self.taken && !self.cancelled
    }

    /// The CLI echoed the user line `uuid`. A steer starts another turn, so a held result no
    /// longer answers the prompt.
    pub(super) fn echoed(&mut self, uuid: &str) -> Echo {
        if let Some(index) = self.steers.remove(uuid) {
            self.result = None;

            return Echo::Steer(index);
        }

        if self.prompt.as_deref() == Some(uuid) {
            self.taken = true;
            self.awake = false;

            return Echo::Prompt;
        }

        Echo::Other
    }

    /// Records the response for a `result`; `false` when it answers nobody. A result before the
    /// prompt's echo ends Claude's own turn when one runs (`awake`); otherwise it answers the
    /// prompt, which the CLI may never echo (a slash command it handles itself).
    pub(super) fn record(&mut self, response: Value) -> bool {
        let own_turn = !self.taken && self.awake;

        self.awake = false;

        if self.done.is_none() || own_turn {
            return false;
        }

        self.result = Some(response);

        true
    }

    /// A cancel before the CLI took the prompt in: `cancel_queued` drops the queued line, so
    /// no turn will answer it, and it ends here as cancelled.
    pub(super) fn cancel_untaken(&mut self) {
        if self.done.is_some() && !self.taken {
            self.result = Some(json!({"stopReason": "cancelled"}));
        }
    }

    /// `claude` is gone: the state change, handing the prompt's `Done` back to run after the
    /// lock drops.
    pub(super) fn take_ended(&mut self) -> Option<Done> {
        self.steers.clear();
        self.fg_bash.clear();
        self.result = None;
        self.prompt = None;
        self.taken = false;
        self.awake = false;

        self.done.take()
    }

    /// Follows the foreground Bash tasks from the CLI's `system` task messages.
    pub(super) fn track_shell(&mut self, message: &Value) {
        let Some(id) = message["task_id"].as_str() else {
            return;
        };

        match message["subtype"].as_str() {
            Some("task_started")
                if message["task_type"] == "local_bash" && message["is_backgrounded"] != true =>
            {
                self.fg_bash.insert(id.to_owned());
            }
            Some("task_updated") if message["patch"]["is_backgrounded"] == true => {
                self.fg_bash.remove(id);
            }
            Some("task_notification") => {
                self.fg_bash.remove(id);

                // A task that ends with no prompt's turn running wakes the CLI into its own.
                if !self.taken {
                    self.awake = true;
                }
            }
            _ => {}
        }
    }

    /// The prompt's `Done` and its result, once no steer is pending; the caller runs it after
    /// dropping the lock.
    pub(super) fn take_finish(&mut self) -> Option<(Done, Value)> {
        if !self.steers.is_empty() {
            return None;
        }

        let result = self.result.take()?;

        self.prompt = None;
        self.taken = false;

        self.done.take().map(|done| (done, result))
    }
}

/// `claude` exited: fails the running prompt, with the callback run after the guard drops.
pub(super) fn end_turn(turn: &Mutex<Turn>) {
    let done = locked(turn).take_ended();

    if let Some(done) = done {
        done(Err("claude exited".to_owned()));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use serde_json::json;

    use super::*;

    #[test]
    fn foreground_bash_is_tracked_from_task_messages() {
        let mut turn = Turn::default();

        turn.track_shell(&json!({"subtype": "task_started", "task_id": "b1", "task_type": "local_bash", "is_backgrounded": false}));
        turn.track_shell(
            &json!({"subtype": "task_started", "task_id": "a1", "task_type": "local_agent"}),
        );
        turn.track_shell(&json!({"subtype": "task_started", "task_id": "b2", "task_type": "local_bash", "is_backgrounded": true}));
        assert_eq!(turn.fg_bash, HashSet::from(["b1".to_owned()]));

        turn.track_shell(&json!({"subtype": "task_updated", "task_id": "b1", "patch": {"is_backgrounded": true}}));
        assert!(turn.fg_bash.is_empty());

        turn.track_shell(
            &json!({"subtype": "task_started", "task_id": "b3", "task_type": "local_bash"}),
        );
        turn.track_shell(
            &json!({"subtype": "task_notification", "task_id": "b3", "status": "completed"}),
        );
        assert!(turn.fg_bash.is_empty());
    }

    #[test]
    fn a_held_result_is_released_once_the_last_steer_is_taken() {
        let (sender, results) = channel();
        let mut turn = Turn::default();

        assert!(
            turn.begin(Box::new(move |result| sender.send(result).unwrap()), "p")
                .is_ok()
        );
        assert_eq!(turn.echoed("p"), Echo::Prompt);
        turn.steers.insert("u-1".to_owned(), Some(1));
        assert!(turn.record(json!({"stopReason": "end_turn"})));
        assert!(
            turn.take_finish().is_none(),
            "a late steer starts another turn"
        );

        turn.steers.remove("u-1");

        let (done, result) = turn.take_finish().unwrap();

        done(Ok(result));
        assert_eq!(results.recv().unwrap().unwrap()["stopReason"], "end_turn");
        assert!(turn.take_finish().is_none());
    }

    #[test]
    fn a_second_prompt_is_refused_and_an_exit_fails_the_first() {
        let (sender, results) = channel();
        let turn = Mutex::new(Turn::default());

        assert!(
            locked(&turn)
                .begin(Box::new(move |result| sender.send(result).unwrap()), "p")
                .is_ok()
        );

        let refused = locked(&turn).begin(Box::new(|_| {}), "q");

        assert_eq!(refused.err().map(|(_, reason)| reason), Some(BUSY));

        locked(&turn).steers.insert("u".to_owned(), None);
        end_turn(&turn);

        assert_eq!(results.recv().unwrap(), Err("claude exited".to_owned()));
        assert!(locked(&turn).steers.is_empty() && locked(&turn).done.is_none());
    }

    #[test]
    fn a_result_before_the_echo_answers_nobody_and_ends_the_own_turn() {
        let mut turn = Turn::default();

        turn.track_shell(&json!({"subtype": "task_notification", "task_id": "b1"}));
        assert!(turn.awake, "a task ending between turns wakes claude");
        assert!(turn.begin(Box::new(|_| {}), "p").is_ok());
        assert!(!turn.steerable(), "a steer would join claude's own turn");
        assert!(!turn.record(json!({"stopReason": "end_turn"})));
        assert!(!turn.awake && turn.take_finish().is_none());

        assert_eq!(turn.echoed("other"), Echo::Other);
        assert_eq!(turn.echoed("p"), Echo::Prompt);
        assert!(turn.steerable());
        assert!(turn.record(json!({"stopReason": "end_turn"})));
        assert!(turn.take_finish().is_some());
    }

    #[test]
    fn a_cancel_before_the_echo_ends_the_prompt_as_cancelled() {
        let mut turn = Turn::default();

        assert!(turn.begin(Box::new(|_| {}), "p").is_ok());
        turn.cancel_untaken();

        let (_, result) = turn.take_finish().unwrap();

        assert_eq!(result, json!({"stopReason": "cancelled"}));
    }

    #[test]
    fn a_result_with_no_echo_and_no_own_turn_answers_the_prompt() {
        let mut turn = Turn::default();

        assert!(turn.begin(Box::new(|_| {}), "p").is_ok());
        assert!(
            turn.record(json!({"stopReason": "end_turn"})),
            "a slash command is never echoed"
        );
        assert!(turn.take_finish().is_some());
    }
}
