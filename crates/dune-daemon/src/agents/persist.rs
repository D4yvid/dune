//! Saving a live session: its transcript slices, its replay point and its resume token, in one
//! transaction.
//!
//! The replay point is the latest `AcpEvent::Seq` applied. A holder line's events come before its
//! seq, so between them the transcript is ahead of the seq; a save asked for then waits for the
//! seq, so the stored items always match the stored replay point.

use std::time::Duration;

use dune_core::transcript::Transcript;
use dune_store::chunks::{self, SliceHashes};
use dune_store::sessions::{self, SessionRow};
use dune_store::{Store, StoreError};
use serde_json::Value;
use tokio::time::Instant;

use crate::hub::now_ms;

/// The debounced save runs at most this often while the transcript changes.
pub(super) const SAVE_EVERY: Duration = Duration::from_secs(5);

pub(super) struct Persist {
    hashes: SliceHashes,
    /// Every holder line up to this seq is folded into the transcript.
    applied_seq: u64,
    /// Events were folded after the latest seq: their line is not complete yet.
    mid_line: bool,
    /// A save was asked for mid-line; it runs at the next seq.
    deferred: bool,
    /// Something changed since the last save.
    dirty: bool,
    last: Instant,
    saved_token: Option<String>,
}

impl Persist {
    pub(super) fn new(applied_seq: u64, saved_token: Option<String>) -> Self {
        Self {
            hashes: SliceHashes::default(),
            applied_seq,
            mid_line: false,
            deferred: false,
            dirty: false,
            last: Instant::now(),
            saved_token,
        }
    }

    /// A new holder journals from seq 1 again.
    pub(super) fn restart_seq(&mut self) {
        self.applied_seq = 0;
        self.mid_line = false;
        self.deferred = false;
        self.dirty = true;
    }

    /// The transcript changed outside any holder line (a prompt, an answer, a turn end).
    pub(super) fn touch(&mut self) {
        self.dirty = true;
    }

    /// Events of a holder line were folded; its seq follows.
    pub(super) fn folded(&mut self) {
        self.dirty = true;
        self.mid_line = true;
    }

    /// The line `seq` is complete; true when a deferred save should run now.
    pub(super) fn seq(&mut self, seq: u64) -> bool {
        self.applied_seq = seq;
        self.mid_line = false;
        self.dirty = true;

        std::mem::take(&mut self.deferred)
    }

    /// When the debounced save is due, if one is.
    pub(super) fn due(&self) -> Option<Instant> {
        (self.dirty && !self.mid_line).then_some(self.last + SAVE_EVERY)
    }

    /// Saves the transcript with the replay point and the resume token. Unless `force`, a save
    /// asked for mid-line is deferred to the next seq. `force` is for points where no line can
    /// follow (the agent is gone) or none was read yet.
    pub(super) async fn save(
        &mut self,
        store: &Store,
        row: &SessionRow,
        transcript: &Transcript,
        force: bool,
    ) -> Result<(), StoreError> {
        if self.mid_line && !force {
            self.deferred = true;

            return Ok(());
        }

        let items = transcript
            .items
            .iter()
            .map(serde_json::to_value)
            .collect::<Result<Vec<Value>, _>>()?;

        let token = transcript.resume_token.clone();
        let connection = (token != self.saved_token)
            .then(|| row.acp_session_id.clone().zip(row.holder_socket.clone()))
            .flatten();

        let (id, seq, cache) = (row.id.clone(), self.applied_seq, self.hashes.clone());
        let stored = token.clone();

        let hashes = store
            .write(move |tx| {
                let hashes = chunks::save_transcript(tx, &id, &items, seq, &cache)?;

                if let Some((acp, socket)) = connection {
                    sessions::set_connection(tx, &id, &acp, stored.as_deref(), &socket, now_ms())?;
                }

                Ok(hashes)
            })
            .await?;

        self.hashes = hashes;
        self.dirty = false;
        self.deferred = false;
        self.last = Instant::now();

        if row.acp_session_id.is_some() && row.holder_socket.is_some() {
            self.saved_token = token;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_waits_for_the_seq_of_a_half_folded_line() {
        let mut persist = Persist::new(0, None);

        persist.folded();

        assert_eq!(persist.due(), None);
        assert!(!persist.seq(1));

        persist.folded();
        persist.deferred = true;

        assert!(persist.seq(2));
        assert!(persist.due().is_some());
    }

    #[test]
    fn nothing_is_due_until_something_changes() {
        let mut persist = Persist::new(7, None);

        assert_eq!(persist.due(), None);

        persist.touch();

        assert_eq!(persist.due(), Some(persist.last + SAVE_EVERY));
    }
}
