//! Failure throttling: a fixed window of failed attempts per client IP, used
//! for logins and for WebSocket token checks.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Length of a window, counted from the first attempt after the previous
/// window ended.
pub const WINDOW: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy)]
struct Window {
    started: Instant,
    failures: u32,
    in_flight: u32,
}

impl Window {
    fn is_open(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) < WINDOW
    }

    /// Starts a fresh window if this one has expired; keeps in-flight counts.
    fn refresh(&mut self, now: Instant) {
        if !self.is_open(now) {
            self.started = now;
            self.failures = 0;
        }
    }
}

/// Counts failed attempts per IP. An attempt reserves a slot before the
/// secret is checked, and failures plus attempts still in flight may not
/// exceed the limit inside one window, so parallel requests cannot slip past
/// it. Once the limit is reached every attempt from that IP is refused until
/// the window ends. A success only releases its slot. Time is passed in,
/// which keeps the window testable without sleeping.
#[derive(Debug)]
pub struct FailureLimiter {
    max_failures: u32,
    windows: Mutex<HashMap<IpAddr, Window>>,
}

/// A reserved login attempt. Call [`Attempt::fail`] on a wrong password;
/// dropping it (a success or an aborted request) releases the slot.
#[derive(Debug)]
pub struct Attempt<'a> {
    limiter: &'a FailureLimiter,
    ip: IpAddr,
    settled: bool,
}

impl FailureLimiter {
    /// A limiter allowing `max_failures` failures per IP within [`WINDOW`].
    #[must_use]
    pub fn new(max_failures: u32) -> FailureLimiter {
        FailureLimiter {
            max_failures,
            windows: Mutex::default(),
        }
    }

    /// Reserves an attempt for `ip`, or `None` if it is rate limited.
    pub fn try_begin(&self, ip: IpAddr, now: Instant) -> Option<Attempt<'_>> {
        let mut windows = self.lock();

        // Idle expired windows carry no information; dropping them bounds memory.
        windows.retain(|_, w| w.in_flight > 0 || w.is_open(now));
        let window = windows.entry(ip).or_insert(Window {
            started: now,
            failures: 0,
            in_flight: 0,
        });

        window.refresh(now);

        if window.failures.saturating_add(window.in_flight) >= self.max_failures {
            return None;
        }

        window.in_flight += 1;

        Some(Attempt {
            limiter: self,
            ip,
            settled: false,
        })
    }

    fn settle(&self, ip: IpAddr, failed_at: Option<Instant>) {
        let mut windows = self.lock();

        if let Some(window) = windows.get_mut(&ip) {
            window.in_flight = window.in_flight.saturating_sub(1);

            if let Some(now) = failed_at {
                window.refresh(now);
                window.failures = window.failures.saturating_add(1);
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<IpAddr, Window>> {
        self.windows.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Attempt<'_> {
    /// Records the attempt as a failure at `now`; its slot stays counted.
    pub fn fail(mut self, now: Instant) {
        self.settled = true;
        self.limiter.settle(self.ip, Some(now));
    }
}

impl Drop for Attempt<'_> {
    fn drop(&mut self) {
        if !self.settled {
            self.limiter.settle(self.ip, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(last: u8) -> IpAddr {
        IpAddr::from([10, 0, 0, last])
    }

    const MAX_FAILURES: u32 = 5;

    fn limiter() -> FailureLimiter {
        FailureLimiter::new(MAX_FAILURES)
    }

    fn fail_times(limiter: &FailureLimiter, ip: IpAddr, count: u32, now: Instant) {
        for _ in 0..count {
            limiter.try_begin(ip, now).unwrap().fail(now);
        }
    }

    #[test]
    fn blocks_after_five_failures_until_the_window_ends() {
        let limiter = limiter();
        let start = Instant::now();

        fail_times(&limiter, ip(1), MAX_FAILURES, start);

        assert!(
            limiter
                .try_begin(ip(1), start + Duration::from_secs(59))
                .is_none()
        );
        assert!(
            limiter
                .try_begin(ip(1), start + Duration::from_secs(60))
                .is_some()
        );
    }

    #[test]
    fn the_limit_is_configurable() {
        let limiter = FailureLimiter::new(10);
        let now = Instant::now();

        fail_times(&limiter, ip(1), 9, now);
        assert!(limiter.try_begin(ip(1), now).is_some());
        fail_times(&limiter, ip(1), 1, now);
        assert!(limiter.try_begin(ip(1), now).is_none());
    }

    #[test]
    fn failures_of_one_ip_do_not_block_another() {
        let limiter = limiter();
        let now = Instant::now();

        fail_times(&limiter, ip(1), MAX_FAILURES, now);

        assert!(limiter.try_begin(ip(1), now).is_none());
        assert!(limiter.try_begin(ip(2), now).is_some());
    }

    #[test]
    fn a_new_window_starts_after_the_old_one_expires() {
        let limiter = limiter();
        let start = Instant::now();

        fail_times(&limiter, ip(1), MAX_FAILURES - 1, start);
        let later = start + Duration::from_secs(61);

        fail_times(&limiter, ip(1), 1, later);

        assert!(limiter.try_begin(ip(1), later).is_some());
    }

    #[test]
    fn attempts_in_flight_count_against_the_limit() {
        let limiter = limiter();
        let now = Instant::now();
        let held: Vec<Attempt<'_>> = (0..MAX_FAILURES)
            .map(|_| limiter.try_begin(ip(1), now).unwrap())
            .collect();

        assert!(limiter.try_begin(ip(1), now).is_none());
        drop(held);
        assert!(limiter.try_begin(ip(1), now).is_some());
    }

    #[test]
    fn successful_attempts_release_their_slot() {
        let limiter = limiter();
        let now = Instant::now();

        for _ in 0..3 * MAX_FAILURES {
            drop(limiter.try_begin(ip(1), now).unwrap());
        }

        assert!(limiter.try_begin(ip(1), now).is_some());
    }
}
