//! What the runs share: a lock per run, the runs that are not over, and the projects whose run
//! is being started.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

/// What the runs share: a lock per run, and the projects whose run is being started.
#[derive(Default)]
pub(crate) struct InitLocks {
    runs: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// The runs that are not over. The service looks at them only: with none, an event costs no
    /// look at the store and holds no reference to the state.
    active: Mutex<BTreeSet<String>>,
    starting: Mutex<HashSet<String>>,
}

impl InitLocks {
    /// The lock that serializes the steps of the run `id`.
    pub(super) fn run_lock(&self, id: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut runs = self.runs.lock().unwrap_or_else(PoisonError::into_inner);

        Arc::clone(runs.entry(id.to_owned()).or_default())
    }

    /// Notes that the run `id` is not over.
    pub(super) fn track(&self, id: &str) {
        self.active
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id.to_owned());
    }

    /// The runs that are not over.
    pub(super) fn active_ids(&self) -> Vec<String> {
        let active = self.active.lock().unwrap_or_else(PoisonError::into_inner);

        active.iter().cloned().collect()
    }

    /// Drops what is kept of a run that is over.
    pub(super) fn forget(&self, id: &str) {
        self.active
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
        self.runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id);
    }

    pub(super) fn begin(&self, project: &str) -> Option<Starting<'_>> {
        let mut starting = self.starting.lock().unwrap_or_else(PoisonError::into_inner);

        starting.insert(project.to_owned()).then(|| Starting {
            locks: self,
            project: project.to_owned(),
        })
    }
}

/// The start of a project's run is in progress; one at a time per project.
pub(super) struct Starting<'a> {
    locks: &'a InitLocks,
    project: String,
}

impl Drop for Starting<'_> {
    fn drop(&mut self) {
        self.locks
            .starting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.project);
    }
}
