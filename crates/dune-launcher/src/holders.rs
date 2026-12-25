//! The holders the launcher started and has not reaped yet, so shutdown can kill them all.

use std::collections::HashMap;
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
