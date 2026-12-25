// Adapted from moe (crates/moe-acp/src/hold.rs), AGPL-3.0-only.
//! The in-RAM journal: agent lines by sequence number, oldest dropped past a byte cap.

use std::collections::VecDeque;
use std::sync::Arc;

#[derive(Debug)]
pub struct Journal {
    lines: VecDeque<(u64, Arc<str>)>,
    bytes: usize,
    cap: usize,
    last: u64,
}

impl Journal {
    pub fn new(cap: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            bytes: 0,
            cap,
            last: 0,
        }
    }

    /// Appends a line and returns its sequence number (the first is 1). The newest line is
    /// always kept, even when it alone is over the cap.
    pub fn push(&mut self, line: String) -> u64 {
        self.last += 1;
        self.bytes += line.len();
        self.lines.push_back((self.last, Arc::from(line)));

        while self.bytes > self.cap && self.lines.len() > 1 {
            if let Some((_, old)) = self.lines.pop_front() {
                self.bytes -= old.len();
            }
        }

        self.last
    }

    pub fn last(&self) -> u64 {
        self.last
    }

    /// The oldest retained sequence number, 0 when the journal is empty.
    pub fn oldest(&self) -> u64 {
        self.lines.front().map_or(0, |(seq, _)| *seq)
    }

    /// The retained lines newer than `seq`, cheap to clone.
    pub fn since(&self, seq: u64) -> Vec<(u64, Arc<str>)> {
        self.lines
            .iter()
            .filter(|(line_seq, _)| *line_seq > seq)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_from_a_seq_and_drops_the_oldest() {
        let mut journal = Journal::new(10);

        for line in ["aaaa", "bbbb", "cccc"] {
            journal.push(line.into());
        }

        let seqs = |from| -> Vec<u64> { journal.since(from).iter().map(|(s, _)| *s).collect() };

        assert_eq!(seqs(0), [2, 3]);
        assert_eq!(seqs(2), [3]);
        assert!(seqs(3).is_empty());
        assert_eq!((journal.oldest(), journal.last()), (2, 3));
    }

    #[test]
    fn an_empty_journal_has_oldest_zero() {
        assert_eq!(Journal::new(10).oldest(), 0);
    }

    #[test]
    fn a_line_over_the_cap_is_still_kept_alone() {
        let mut journal = Journal::new(2);

        journal.push("aaaa".into());
        journal.push("bbbb".into());

        assert_eq!(journal.oldest(), 2);
    }
}
