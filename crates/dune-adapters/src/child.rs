//! The engine process an adapter drives: its exit status once its stdout closed.

use std::process::Child;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::locked;

/// How long an engine may outlive its stdout before it is killed.
const EXIT_GRACE: Duration = Duration::from_secs(5);
const EXIT_POLL: Duration = Duration::from_millis(50);

/// `engine`'s exit status; 1 when it died by a signal or cannot be read. One that outlives its
/// stdout by `EXIT_GRACE` is killed. The `child` lock is never held across a wait.
pub(crate) fn exit_status(child: &Mutex<Child>, engine: &str) -> i32 {
    let deadline = Instant::now() + EXIT_GRACE;

    loop {
        let polled = locked(child).try_wait();

        match polled {
            Ok(Some(status)) => return status.code().unwrap_or(1),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(EXIT_POLL),
            Ok(None) => break,
            Err(error) => {
                tracing::warn!(%error, engine, "cannot read the engine's exit status");

                return 1;
            }
        }
    }

    tracing::warn!(
        engine,
        "the engine closed its stdout but lingers: killing it"
    );

    stop(&mut locked(child))
}

/// Kills `child` and reaps it (at once, once killed); its exit status, 1 for a signal.
pub(crate) fn stop(child: &mut Child) -> i32 {
    // A child that exited just before the kill still has its own status to reap.
    kill(child);

    child
        .wait()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(1)
}

/// Kills `child` if it still runs.
pub(crate) fn kill(child: &mut Child) {
    if let Err(error) = child.kill() {
        tracing::debug!(%error, "the engine was already gone");
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    #[test]
    fn stopping_an_engine_that_just_exited_reports_its_own_status() {
        let mut child = Command::new("/bin/sh")
            .args(["-c", "exit 7"])
            .spawn()
            .unwrap();

        // It exits between the last poll and the kill: unreaped, its status still waits.
        std::thread::sleep(Duration::from_millis(300));

        assert_eq!(stop(&mut child), 7);
    }

    #[test]
    fn an_engine_that_exited_reports_its_status() {
        let child = Command::new("/bin/sh")
            .args(["-c", "exit 4"])
            .spawn()
            .unwrap();

        assert_eq!(exit_status(&Mutex::new(child), "sh"), 4);
    }
}
