//! The holders the launcher started and has not reaped yet, so shutdown can kill them all, and
//! the sessions whose spawn is still in flight.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use dune_acp::process::AgentGroup;

/// Live holder process groups by leader pid.
#[derive(Clone, Debug, Default)]
pub struct Holders(Arc<Mutex<HashMap<u32, Arc<AgentGroup>>>>);

impl Holders {
    pub(crate) fn insert(&self, pid: u32, group: Arc<AgentGroup>) {
        self.lock().insert(pid, group);
    }

    pub(crate) fn remove(&self, pid: u32) {
        self.lock().remove(&pid);
    }

    /// SIGKILLs every holder group that is still running. Each holder's sandbox runs with
    /// `--die-with-parent`, so its PID namespace and every agent in it go with it.
    pub fn kill_all(&self) {
        let groups: Vec<Arc<AgentGroup>> = self.lock().values().cloned().collect();

        for group in groups {
            group.kill();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u32, Arc<AgentGroup>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Sessions whose `spawn_holder` is in flight: a second one for the same session is a conflict.
#[derive(Clone, Debug, Default)]
pub struct Pending(Arc<Mutex<HashSet<String>>>);

impl Pending {
    /// Claims `session`, or `None` when a spawn for it is already in flight. The claim is
    /// released when the returned value is dropped, on every exit path.
    pub(crate) fn claim(&self, session: &str) -> Option<Claim> {
        let mut sessions = self.0.lock().unwrap_or_else(PoisonError::into_inner);

        if !sessions.insert(session.to_owned()) {
            return None;
        }

        Some(Claim {
            pending: self.clone(),
            session: session.to_owned(),
        })
    }
}

/// A claimed session; dropping it releases the claim.
pub(crate) struct Claim {
    pending: Pending,
    session: String,
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.pending
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.session);
    }
}
