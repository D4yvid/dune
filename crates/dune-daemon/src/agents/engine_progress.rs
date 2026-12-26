//! Rate-limiting the progress of an engine operation: the latest line wins, and the lines it
//! replaced are counted.

use std::time::Duration;

use tokio::time::Instant;

/// One progress event to publish: the line, and how many lines were dropped since the last one.
pub(super) type Emit = (String, u32);

/// At most one event per `interval`.
#[derive(Debug)]
pub(super) struct Coalescer {
    interval: Duration,
    last: Option<Instant>,
    pending: Option<String>,
    dropped: u32,
}

impl Coalescer {
    pub(super) fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: None,
            pending: None,
            dropped: 0,
        }
    }

    /// A new line that already carries `skipped` dropped lines: it replaces a waiting one (which
    /// counts as dropped), and goes out at once when the interval since the last event has passed.
    pub(super) fn push(&mut self, line: String, skipped: u32, now: Instant) -> Option<Emit> {
        self.dropped = self.dropped.saturating_add(skipped);

        if self.pending.replace(line).is_some() {
            self.dropped = self.dropped.saturating_add(1);
        }

        self.flush(now)
    }

    /// How long until the waiting line may go out; `None` when none waits.
    pub(super) fn wait(&self, now: Instant) -> Option<Duration> {
        self.pending.as_ref()?;

        let due = self.last.map(|last| last + self.interval);

        Some(due.map_or(Duration::ZERO, |due| due.saturating_duration_since(now)))
    }

    /// The waiting line, when its time has come.
    pub(super) fn flush(&mut self, now: Instant) -> Option<Emit> {
        if self.wait(now)? > Duration::ZERO {
            return None;
        }

        self.finish(now)
    }

    /// The waiting line, whatever the time (the operation ended).
    pub(super) fn finish(&mut self, now: Instant) -> Option<Emit> {
        let line = self.pending.take()?;

        self.last = Some(now);

        Some((line, std::mem::take(&mut self.dropped)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: Duration = Duration::from_millis(500);

    fn line(text: &str) -> String {
        text.to_owned()
    }

    #[test]
    fn the_first_line_goes_out_at_once_and_a_burst_waits_for_the_interval() {
        let start = Instant::now();
        let mut coalescer = Coalescer::new(STEP);

        assert_eq!(coalescer.push(line("a"), 0, start), Some((line("a"), 0)));
        assert_eq!(coalescer.push(line("b"), 0, start), None);
        assert_eq!(coalescer.push(line("c"), 0, start), None);
        assert_eq!(coalescer.wait(start), Some(STEP));
        assert_eq!(coalescer.flush(start + STEP / 2), None);
        // "b" was replaced by "c": one line dropped.
        assert_eq!(coalescer.flush(start + STEP), Some((line("c"), 1)));
        assert_eq!(coalescer.wait(start + STEP), None);
    }

    #[test]
    fn a_line_after_a_quiet_interval_goes_out_at_once() {
        let start = Instant::now();
        let mut coalescer = Coalescer::new(STEP);

        coalescer.push(line("a"), 0, start);

        assert_eq!(
            coalescer.push(line("b"), 0, start + STEP * 2),
            Some((line("b"), 0))
        );
    }

    #[test]
    fn lines_dropped_upstream_count_into_the_event() {
        let start = Instant::now();
        let mut coalescer = Coalescer::new(STEP);

        assert_eq!(coalescer.push(line("a"), 3, start), Some((line("a"), 3)));
        assert_eq!(coalescer.push(line("b"), 2, start), None);
        assert_eq!(coalescer.push(line("c"), 4, start), None);
        // "b" was replaced (1) with the 2 it carried, and "c" carried 4.
        assert_eq!(coalescer.finish(start), Some((line("c"), 7)));
    }

    #[test]
    fn finish_sends_the_waiting_line_early_and_counts_add_up() {
        let start = Instant::now();
        let mut coalescer = Coalescer::new(STEP);
        let mut events = 0_u32;
        let mut skipped = 0_u32;

        for n in 0..100 {
            if let Some((_, dropped)) = coalescer.push(format!("line {n}"), 0, start) {
                events += 1;
                skipped += dropped;
            }
        }

        let (last, dropped) = coalescer.finish(start).unwrap();

        events += 1;
        skipped += dropped;

        assert_eq!(last, "line 99");
        assert_eq!(events + skipped, 100);
        assert_eq!(coalescer.finish(start), None);
    }
}
