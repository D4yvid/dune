//! Per-connection command throttling for the WebSocket.

use std::time::{Duration, Instant};

use super::bucket::{Rate, TokenBucket};

/// Rejected commands within [`REJECT_WINDOW`] that close the connection.
pub const MAX_REJECTED: u32 = 500;
/// Window for [`MAX_REJECTED`], counted from the first rejection after the
/// previous window ended.
pub const REJECT_WINDOW: Duration = Duration::from_secs(10);

/// What to do with one incoming command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Within the limit: run it.
    Allow,
    /// Over the limit: answer `rate_limited`, keep the connection.
    Reject,
    /// Flooding: close the connection.
    Close,
}

/// A token bucket for one connection, plus a count of rejections: a client
/// that keeps sending far over the limit is disconnected.
#[derive(Debug)]
pub struct CommandLimiter {
    rate: Rate,
    bucket: TokenBucket,
    window_start: Instant,
    rejected: u32,
}

impl CommandLimiter {
    #[must_use]
    pub fn new(rate: Rate, now: Instant) -> CommandLimiter {
        CommandLimiter {
            rate,
            bucket: TokenBucket::full(rate, now),
            window_start: now,
            rejected: 0,
        }
    }

    /// Judges one command arriving at `now`.
    pub fn check(&mut self, now: Instant) -> Verdict {
        if self.bucket.try_take(self.rate, now).is_ok() {
            return Verdict::Allow;
        }

        if now.saturating_duration_since(self.window_start) >= REJECT_WINDOW {
            self.window_start = now;
            self.rejected = 0;
        }

        self.rejected = self.rejected.saturating_add(1);

        if self.rejected > MAX_REJECTED {
            Verdict::Close
        } else {
            Verdict::Reject
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: Rate = Rate {
        burst: 2,
        per_sec: 1,
    };

    #[test]
    fn allows_the_burst_then_rejects() {
        let now = Instant::now();
        let mut limiter = CommandLimiter::new(RATE, now);

        assert_eq!(limiter.check(now), Verdict::Allow);
        assert_eq!(limiter.check(now), Verdict::Allow);
        assert_eq!(limiter.check(now), Verdict::Reject);
        assert_eq!(limiter.check(now + Duration::from_secs(1)), Verdict::Allow);
    }

    #[test]
    fn closes_after_too_many_rejections_within_the_window() {
        let now = Instant::now();
        let mut limiter = CommandLimiter::new(RATE, now);

        limiter.check(now);
        limiter.check(now);
        for _ in 0..MAX_REJECTED {
            assert_eq!(limiter.check(now), Verdict::Reject);
        }

        assert_eq!(limiter.check(now), Verdict::Close);
    }

    #[test]
    fn rejections_spread_over_windows_do_not_close() {
        let rate = Rate {
            burst: 1,
            per_sec: 1,
        };

        let start = Instant::now();
        let mut limiter = CommandLimiter::new(rate, start);

        limiter.check(start);
        for _ in 0..MAX_REJECTED {
            assert_eq!(limiter.check(start), Verdict::Reject);
        }

        // Ten seconds later the bucket is full again: spend it first.
        let later = start + REJECT_WINDOW;

        assert_eq!(limiter.check(later), Verdict::Allow);
        assert_eq!(limiter.check(later), Verdict::Reject);
    }
}
