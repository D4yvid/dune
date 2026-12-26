//! The mark of a session being deleted.

use super::manager::SessionManager;
use super::starts::Raised;

/// Marks a session as being deleted until it is dropped.
pub(super) struct Deleting<'a> {
    manager: &'a SessionManager,
    id: String,
    /// What the mark raised on the start in flight; undone unless the delete commits.
    raised: Option<Raised>,
    committed: bool,
}

impl<'a> Deleting<'a> {
    pub(super) fn new(manager: &'a SessionManager, id: &str, raised: Option<Raised>) -> Self {
        Self {
            manager,
            id: id.to_owned(),
            raised,
            committed: false,
        }
    }

    /// The session is gone for good: what the mark raised stays.
    pub(super) fn commit(&mut self) {
        self.committed = true;
    }
}

impl Drop for Deleting<'_> {
    fn drop(&mut self) {
        self.manager.marked().remove(&self.id);

        // A delete that failed leaves the session (and a start still in flight) as it was.
        if let Some(raised) = self.raised.filter(|_| !self.committed) {
            self.manager.starts.undo(&self.id, raised);
        }
    }
}
