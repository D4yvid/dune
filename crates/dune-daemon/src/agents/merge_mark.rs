//! The mark of a session being merged: one merge of a session at a time, none while it is being
//! deleted, and no delete while one runs (the delete is refused, not queued, so no lock is held
//! across the merge and a delete never waits on git).

use std::collections::HashSet;
use std::sync::{MutexGuard, PoisonError};

use dune_proto::ErrorCode;

use super::manager::{DELETING, SessionManager};
use crate::server::Failure;

/// Why a second merge of a session, or its delete, is refused while a merge runs.
pub(super) const MERGING: &str = "a merge of this session is already running";

/// Marks a session as being merged until it is dropped.
pub(super) struct Merging<'a> {
    manager: &'a SessionManager,
    id: String,
}

impl SessionManager {
    pub(super) fn merges(&self) -> MutexGuard<'_, HashSet<String>> {
        self.merging.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Marks `id` as being merged; refused while it is being deleted or merged.
    pub(super) fn begin_merge(&self, id: &str) -> Result<Merging<'_>, Failure> {
        // The delete mark first, as in `begin_delete`.
        let marks = self.marked();

        if marks.contains(id) {
            return Err(Failure::new(ErrorCode::Conflict, DELETING));
        }

        if !self.merges().insert(id.to_owned()) {
            return Err(Failure::new(ErrorCode::Conflict, MERGING));
        }

        Ok(Merging {
            manager: self,
            id: id.to_owned(),
        })
    }
}

impl Drop for Merging<'_> {
    fn drop(&mut self) {
        self.manager.merges().remove(&self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::SessionTimings;

    #[test]
    fn a_merge_excludes_a_second_merge_and_a_delete() {
        let manager = SessionManager::new(SessionTimings::default());
        let merge = manager.begin_merge("s_1").ok().unwrap();

        assert_eq!(manager.begin_merge("s_1").err().unwrap().message(), MERGING);
        assert_eq!(manager.begin_delete("s_1").err(), Some(MERGING));
        assert!(manager.begin_merge("s_2").is_ok());

        drop(merge);

        let delete = manager.begin_delete("s_1").unwrap();

        assert_eq!(
            manager.begin_merge("s_1").err().unwrap().message(),
            DELETING
        );

        drop(delete);

        assert!(manager.begin_merge("s_1").is_ok());
    }
}
