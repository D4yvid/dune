//! Failure throttling: a fixed window of failed attempts per client IP, used
//! for logins and for WebSocket token checks.

use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::table::{MAX_ENTRIES, ROOM_EVERY, Table};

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

    /// Idle windows carry no information and may be dropped.
    fn is_idle(&self, now: Instant) -> bool {
        self.in_flight == 0 && !self.is_open(now)
    }

    /// Time until this window ends.
    fn remaining(&self, now: Instant) -> Duration {
        WINDOW.saturating_sub(now.saturating_duration_since(self.started))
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
/// which keeps the window testable without sleeping. At most a fixed number
/// of IPs is tracked (see [`super::table`]).
#[derive(Debug)]
pub struct FailureLimiter {
    max_failures: u32,
    windows: Mutex<Table<Window>>,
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
        FailureLimiter::with_capacity(max_failures, MAX_ENTRIES)
    }

    /// Like [`FailureLimiter::new`], tracking at most `capacity` IPs.
    #[must_use]
    pub fn with_capacity(max_failures: u32, capacity: usize) -> FailureLimiter {
        FailureLimiter {
            max_failures,
            windows: Mutex::new(Table::new(capacity)),
        }
    }

    /// Reserves an attempt for `ip`, or returns how long it stays refused.
    pub fn try_begin(&self, ip: IpAddr, now: Instant) -> Result<Attempt<'_>, Duration> {
        let mut windows = self.lock();
        let fresh = || Window {
            started: now,
            failures: 0,
            in_flight: 0,
        };

        let window = windows
            .entry(ip, now, fresh, |w| w.is_idle(now))
            .ok_or(ROOM_EVERY)?;

        window.refresh(now);

        if window.failures.saturating_add(window.in_flight) >= self.max_failures {
            return Err(window.remaining(now));
        }

        window.in_flight += 1;

        Ok(Attempt {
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

    fn lock(&self) -> MutexGuard<'_, Table<Window>> {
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
                .is_err()
        );
        assert!(
            limiter
                .try_begin(ip(1), start + Duration::from_secs(60))
                .is_ok()
        );
    }

    #[test]
    fn the_limit_is_configurable() {
        let limiter = FailureLimiter::new(10);
        let now = Instant::now();

        fail_times(&limiter, ip(1), 9, now);
        assert!(limiter.try_begin(ip(1), now).is_ok());
        fail_times(&limiter, ip(1), 1, now);
        assert!(limiter.try_begin(ip(1), now).is_err());
    }

    #[test]
    fn failures_of_one_ip_do_not_block_another() {
        let limiter = limiter();
        let now = Instant::now();

        fail_times(&limiter, ip(1), MAX_FAILURES, now);

        assert!(limiter.try_begin(ip(1), now).is_err());
        assert!(limiter.try_begin(ip(2), now).is_ok());
    }

    #[test]
    fn a_new_window_starts_after_the_old_one_expires() {
        let limiter = limiter();
        let start = Instant::now();

        fail_times(&limiter, ip(1), MAX_FAILURES - 1, start);
        let later = start + Duration::from_secs(61);

        fail_times(&limiter, ip(1), 1, later);

        assert!(limiter.try_begin(ip(1), later).is_ok());
    }

    #[test]
    fn attempts_in_flight_count_against_the_limit() {
        let limiter = limiter();
        let now = Instant::now();
        let held: Vec<Attempt<'_>> = (0..MAX_FAILURES)
            .map(|_| limiter.try_begin(ip(1), now).unwrap())
            .collect();

        assert!(limiter.try_begin(ip(1), now).is_err());
        drop(held);
        assert!(limiter.try_begin(ip(1), now).is_ok());
    }

    #[test]
    fn a_refused_ip_is_told_the_rest_of_its_window() {
        let limiter = limiter();
        let start = Instant::now();

        fail_times(&limiter, ip(1), MAX_FAILURES, start);

        let wait = limiter
            .try_begin(ip(1), start + Duration::from_secs(20))
            .unwrap_err();

        assert_eq!(wait, Duration::from_secs(40));
    }

    #[test]
    fn a_full_table_refuses_new_ips_until_a_window_is_idle() {
        let limiter = FailureLimiter::with_capacity(MAX_FAILURES, 2);
        let start = Instant::now();

        fail_times(&limiter, ip(1), 1, start);
        fail_times(&limiter, ip(2), 1, start + Duration::from_secs(30));

        assert!(limiter.try_begin(ip(3), start).is_err());

        // Window 1 has ended and nothing is in flight: it makes room.
        let later = start + WINDOW;

        assert!(limiter.try_begin(ip(3), later).is_ok());
        assert!(limiter.try_begin(ip(1), later).is_err());
    }

    #[test]
    fn successful_attempts_release_their_slot() {
        let limiter = limiter();
        let now = Instant::now();

        for _ in 0..3 * MAX_FAILURES {
            drop(limiter.try_begin(ip(1), now).unwrap());
        }

        assert!(limiter.try_begin(ip(1), now).is_ok());
    }
}
