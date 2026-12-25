//! Saving a live session: its changed transcript slices, its replay point and its resume token,
//! in one transaction.
//!
//! The replay point is the latest `AcpEvent::Seq` applied. A holder line's events come before its
//! seq, so between them the transcript is ahead of the seq; a save asked for then waits for the
//! seq, so the stored items always match the stored replay point.

use std::collections::BTreeSet;
use std::time::Duration;

use dune_core::transcript::{Changes, Transcript};
use dune_store::chunks::{self, CHUNK_ITEMS};
use dune_store::sessions::{self, SessionRow};
use dune_store::{Store, StoreError};
use serde_json::Value;
use tokio::time::Instant;

use crate::hub::now_ms;

/// The debounced save runs at most this often while the transcript changes.
pub(super) const SAVE_EVERY: Duration = Duration::from_secs(5);
/// A failing save is retried after this, doubling up to [`MAX_BACKOFF`].
const FIRST_BACKOFF: Duration = Duration::from_secs(1);
const MAX_BACKOFF: Duration = Duration::from_secs(60);
/// A streak of failing saves is logged at most this often.
const LOG_EVERY: Duration = Duration::from_secs(60);

pub(super) struct Persist {
    /// Every holder line up to this seq is folded into the transcript.
    applied_seq: u64,
    /// Events were folded after the latest seq: their line is not complete yet.
    mid_line: bool,
    /// A save was asked for mid-line; it runs at the next seq.
    deferred: bool,
    /// Something changed since the last save.
    dirty: bool,
    /// Slices whose items changed since the last save.
    slices: BTreeSet<usize>,
    /// How many items the store holds.
    saved_len: usize,
    last: Instant,
    /// Set while saves fail: the wait before the next attempt.
    backoff: Option<Duration>,
    /// When the current streak of failures was last logged.
    logged: Option<Instant>,
    saved_token: Option<String>,
}

impl Persist {
    /// `saved_len` is how many items the store already holds.
    pub(super) fn new(applied_seq: u64, saved_token: Option<String>, saved_len: usize) -> Self {
        Self {
            applied_seq,
            mid_line: false,
            deferred: false,
            dirty: false,
            slices: BTreeSet::new(),
            saved_len,
            last: Instant::now(),
            backoff: None,
            logged: None,
            saved_token,
        }
    }

    /// The replay point: every holder line up to it is folded.
    pub(super) fn applied(&self) -> u64 {
        self.applied_seq
    }

    /// A new holder journals from seq 1 again.
    pub(super) fn restart_seq(&mut self) {
        self.applied_seq = 0;
        self.mid_line = false;
        self.deferred = false;
        self.dirty = true;
    }

    /// Something to save that is not an item (the seq, the resume token, a close).
    pub(super) fn touch(&mut self) {
        self.dirty = true;
    }

    /// The items `changes` names changed outside any holder line (a prompt, an answer, a turn
    /// end).
    pub(super) fn changed(&mut self, changes: &Changes) {
        self.dirty = true;
        self.slices
            .extend(changes.iter().map(|index| index / CHUNK_ITEMS));
    }

    /// Events of a holder line changed `changes`; its seq follows.
    pub(super) fn folded(&mut self, changes: &Changes) {
        self.changed(changes);
        self.mid_line = true;
    }

    /// The line `seq` is complete; true when a deferred save should run now.
    pub(super) fn seq(&mut self, seq: u64) -> bool {
        self.applied_seq = seq;
        self.mid_line = false;
        self.dirty = true;

        std::mem::take(&mut self.deferred)
    }

    /// When the debounced save (or the retry of a failed one) is due, if one is.
    pub(super) fn due(&self) -> Option<Instant> {
        let wait = self.backoff.unwrap_or(SAVE_EVERY);

        (self.dirty && !self.mid_line).then_some(self.last + wait)
    }

    #[cfg(test)]
    fn pending_slices(&self) -> Vec<usize> {
        self.slices.iter().copied().collect()
    }

    /// The changed slices to write, and how many slices the transcript has. A transcript that
    /// shrank rewrites its new last slice.
    fn slices_to_write(
        &self,
        items: &[dune_proto::model::transcript::SessionItem],
    ) -> (Vec<usize>, usize) {
        let count = items.len().div_ceil(CHUNK_ITEMS);
        let mut slices = self.slices.clone();

        if items.len() < self.saved_len && count > 0 {
            slices.insert(count - 1);
        }

        (
            slices.into_iter().filter(|index| *index < count).collect(),
            count,
        )
    }

    /// Saves the changed slices with the replay point and the resume token. Unless `force`, a
    /// save asked for mid-line is deferred to the next seq. `force` is for points where no line
    /// can follow (the agent is gone) or none was read yet. A failure is logged (once per minute
    /// while it lasts) and retried with a growing delay.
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

        let written = self.write(store, row, transcript).await;

        match &written {
            Ok(()) => self.succeeded(row, transcript),
            Err(error) => self.failed(row, error),
        }

        written
    }

    async fn write(
        &self,
        store: &Store,
        row: &SessionRow,
        transcript: &Transcript,
    ) -> Result<(), StoreError> {
        let (indices, count) = self.slices_to_write(&transcript.items);
        let slices = indices
            .into_iter()
            .map(|index| {
                let slice = transcript
                    .items
                    .iter()
                    .skip(index * CHUNK_ITEMS)
                    .take(CHUNK_ITEMS);
                let values = slice
                    .map(serde_json::to_value)
                    .collect::<Result<Vec<Value>, _>>()?;

                Ok((index, values))
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        let token = transcript.resume_token.clone();
        let connection = (token != self.saved_token)
            .then(|| row.acp_session_id.clone().zip(row.holder_socket.clone()))
            .flatten();
        let (id, seq) = (row.id.clone(), self.applied_seq);

        store
            .write(move |tx| {
                chunks::save_slices(tx, &id, &slices, count, seq)?;

                if let Some((acp, socket)) = connection {
                    sessions::set_connection(tx, &id, &acp, token.as_deref(), &socket, now_ms())?;
                }

                Ok(())
            })
            .await
    }

    fn succeeded(&mut self, row: &SessionRow, transcript: &Transcript) {
        if self.backoff.take().is_some() {
            tracing::info!(session = %row.id, "transcript saves work again");
        }

        self.logged = None;
        self.slices.clear();
        self.saved_len = transcript.items.len();
        self.dirty = false;
        self.deferred = false;
        self.last = Instant::now();

        if row.acp_session_id.is_some() && row.holder_socket.is_some() {
            self.saved_token = transcript.resume_token.clone();
        }
    }

    fn failed(&mut self, row: &SessionRow, error: &StoreError) {
        let now = Instant::now();
        let backoff = self
            .backoff
            .map_or(FIRST_BACKOFF, |backoff| (backoff * 2).min(MAX_BACKOFF));

        self.backoff = Some(backoff);
        self.last = now;

        if self.logged.is_none_or(|logged| now >= logged + LOG_EVERY) {
            self.logged = Some(now);
            tracing::error!(%error, session = %row.id, retry_in = ?backoff, "cannot save the transcript");
        }
    }
}

#[cfg(test)]
mod tests;
