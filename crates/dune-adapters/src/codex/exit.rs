//! The app-server's exit: what the reader does when its stdout closes, and how a setup that
//! failed because it went away waits for that.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::Codex;
use super::rpc::EXITED;
use super::translate::OnEnd;
use crate::child;
use crate::launch::EngineExit;
use crate::locked;

/// How long a setup that failed because the app-server is going away waits for its exit to be
/// handled: the reader may give a lingering app-server `EXIT_GRACE` before it kills it.
const EXIT_LIMIT: Duration = Duration::from_secs(15);

/// How long a failed setup watches a live app-server for an exit right after its answer.
const SETUP_EXIT_GRACE: Duration = Duration::from_millis(500);
const EXIT_POLL: Duration = Duration::from_millis(20);

impl Codex {
    /// When stdout closes: fail every waiting request and the running prompt, then, unless the
    /// adapter stopped the app-server itself, report its exit status.
    pub(super) fn on_end(self: &Arc<Self>, on_exit: Option<EngineExit>) -> OnEnd {
        let weak = Arc::downgrade(self);

        Box::new(move || {
            tracing::warn!("codex exited");

            let Some(me) = weak.upgrade() else {
                return;
            };

            me.end(on_exit.as_ref());
            me.ended.set();
        })
    }

    /// The app-server's stdout closed: see `on_end`.
    fn end(&self, on_exit: Option<&EngineExit>) {
        self.rpc.close();

        // A held usage limit gets no completion now: show it, the prompt fails with the exit.
        self.show_held_quota();

        let done = locked(&self.turn).take_failed();

        if let Some(done) = done {
            done(Err(EXITED.to_owned()));
        }

        if self.closing.load(Ordering::SeqCst) {
            return;
        }

        if let Some(on_exit) = on_exit {
            on_exit(child::exit_status(&self.child, "codex"));
        }
    }

    /// A setup that failed because the app-server is going away waits until the reader handled
    /// its exit: dropped first, this adapter would take the exit for its own stop and never
    /// report it, and `dune acp codex` would outlive its engine. Going away: a write failed,
    /// its stdout closed, or it exits within `SETUP_EXIT_GRACE` (an error answer, then exit).
    /// A codex that exits more than `SETUP_EXIT_GRACE` after its error answer, while its stdout
    /// is still open, is not waited for: that exit is still not reported.
    pub(super) fn await_exit(&self) {
        let going = self.rpc.gone() || self.exits_within(SETUP_EXIT_GRACE);

        if going && !self.ended.wait(EXIT_LIMIT) {
            tracing::warn!("codex went away during the setup, but its exit was never handled");
        }
    }

    /// Whether the app-server has exited, or exits within `grace`. Its status stays readable.
    fn exits_within(&self, grace: Duration) -> bool {
        let deadline = Instant::now() + grace;

        loop {
            let exited = matches!(locked(&self.child).try_wait(), Ok(Some(_)));

            if exited || Instant::now() >= deadline {
                return exited;
            }

            std::thread::sleep(EXIT_POLL);
        }
    }
}

/// A flag the reader thread raises once it has handled the app-server's exit.
#[derive(Default)]
pub(super) struct Ended {
    done: Mutex<bool>,
    wake: Condvar,
}

impl Ended {
    /// The exit was handled: every waiter goes on.
    pub(super) fn set(&self) {
        *locked(&self.done) = true;
        self.wake.notify_all();
    }

    /// Waits at most `limit` for `set`; whether it came.
    pub(super) fn wait(&self, limit: Duration) -> bool {
        let done = locked(&self.done);
        let (done, _) = self
            .wake
            .wait_timeout_while(done, limit, |done| !*done)
            .unwrap_or_else(PoisonError::into_inner);

        *done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_ends_when_set_or_at_its_limit() {
        let ended = Arc::new(Ended::default());

        assert!(!ended.wait(Duration::from_millis(20)));

        let setter = Arc::clone(&ended);

        std::thread::spawn(move || setter.set());

        assert!(ended.wait(Duration::from_secs(15)));
        assert!(ended.wait(Duration::ZERO));
    }
}
