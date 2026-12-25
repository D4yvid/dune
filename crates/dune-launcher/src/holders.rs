//! The holders the launcher started and has not reaped yet, so shutdown can kill them all, and
//! the sessions whose spawn is still in flight.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

use dune_acp::process::AgentGroup;

/// A holder's session and its process group.
type Held = (String, Arc<AgentGroup>);

/// Live holder process groups by leader pid, with the session each one holds.
#[derive(Clone, Debug, Default)]
pub struct Holders(Arc<Mutex<HashMap<u32, Held>>>);

impl Holders {
    pub(crate) fn insert(&self, pid: u32, session: &str, group: Arc<AgentGroup>) {
        self.lock().insert(pid, (session.to_owned(), group));
    }

    /// SIGKILLs the holder group of `session`; `false` when none runs.
    pub fn kill_session(&self, session: &str) -> bool {
        let groups: Vec<Arc<AgentGroup>> = self
            .lock()
            .values()
            .filter(|(held, _)| held == session)
            .map(|(_, group)| Arc::clone(group))
            .collect();

        for group in &groups {
            group.kill();
        }

        !groups.is_empty()
    }

    pub(crate) fn remove(&self, pid: u32) {
        self.lock().remove(&pid);
    }

    /// SIGKILLs every holder group that is still running. Each holder's sandbox runs with
    /// `--die-with-parent`, so its PID namespace and every agent in it go with it.
    pub fn kill_all(&self) {
        let groups: Vec<Arc<AgentGroup>> = self
            .lock()
            .values()
            .map(|(_, group)| Arc::clone(group))
            .collect();

        for group in groups {
            group.kill();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u32, Held>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Sessions whose `spawn_holder` is in flight: a second one for the same session is a conflict,
/// and none starts once the launcher is stopping.
#[derive(Clone, Debug, Default)]
pub struct Pending(Arc<Mutex<PendingState>>);

#[derive(Debug, Default)]
struct PendingState {
    sessions: HashSet<String>,
    stopping: bool,
}

/// Why a session cannot be claimed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Busy {
    /// A spawn for this session is already in flight.
    InFlight,
    /// The launcher is stopping: no new holder may start.
    Stopping,
}

/// How often [`Pending::wait_idle`] looks again.
const IDLE_POLL: Duration = Duration::from_millis(20);

impl Pending {
    /// Claims `session`. The claim is released when the returned value is dropped, on every exit
    /// path.
    pub(crate) fn claim(&self, session: &str) -> Result<Claim, Busy> {
        let mut state = self.lock();

        if state.stopping {
            return Err(Busy::Stopping);
        }

        if !state.sessions.insert(session.to_owned()) {
            return Err(Busy::InFlight);
        }

        Ok(Claim {
            pending: self.clone(),
            session: session.to_owned(),
        })
    }

    /// Refuses every later claim; claims already taken run to their end.
    pub fn stop(&self) {
        self.lock().stopping = true;
    }

    /// Waits until no claim is left, for at most `limit`; `false` when some still were.
    pub async fn wait_idle(&self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;

        loop {
            if self.lock().sessions.is_empty() {
                return true;
            }

            if Instant::now() >= deadline {
                return false;
            }

            tokio::time::sleep(IDLE_POLL).await;
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, PendingState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A claimed session; dropping it releases the claim.
pub(crate) struct Claim {
    pending: Pending,
    session: String,
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.pending.lock().sessions.remove(&self.session);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn killing_a_session_kills_only_its_holder_group() {
        use std::os::unix::process::CommandExt;

        let spawn = || {
            std::process::Command::new("sleep")
                .arg("30")
                .process_group(0)
                .spawn()
                .unwrap()
        };
        let (mut mine, mut other) = (spawn(), spawn());
        let holders = Holders::default();

        holders.insert(mine.id(), "s_1", Arc::new(AgentGroup::new(mine.id())));
        holders.insert(other.id(), "s_2", Arc::new(AgentGroup::new(other.id())));

        assert!(holders.kill_session("s_1"));
        assert!(!holders.kill_session("s_3"));
        assert!(mine.wait().is_ok());
        assert!(other.try_wait().unwrap().is_none());

        other.kill().unwrap();
        other.wait().unwrap();
    }

    #[test]
    fn a_claim_after_stop_is_refused() {
        let pending = Pending::default();

        assert!(pending.claim("s_1").is_ok());

        pending.stop();

        assert!(matches!(pending.claim("s_2"), Err(Busy::Stopping)));
    }

    #[test]
    fn a_claim_in_flight_refuses_a_second_one_until_dropped() {
        let pending = Pending::default();
        let claim = pending.claim("s_1");

        assert!(matches!(pending.claim("s_1"), Err(Busy::InFlight)));
        drop(claim);
        assert!(pending.claim("s_1").is_ok());
    }

    #[tokio::test]
    async fn the_idle_wait_ends_when_the_last_claim_drops() {
        let pending = Pending::default();
        let claim = pending.claim("s_1");
        let started = Instant::now();

        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            drop(claim);
        });

        assert!(pending.wait_idle(Duration::from_secs(5)).await);
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn the_idle_wait_is_bounded() {
        let pending = Pending::default();
        let _claim = pending.claim("s_1");
        let started = Instant::now();

        assert!(!pending.wait_idle(Duration::from_millis(200)).await);
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
