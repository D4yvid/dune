//! Login throttling: a fixed window of failed attempts per client IP.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Failed logins allowed per IP within one window.
pub const MAX_FAILURES: u32 = 5;
/// Length of a window, counted from its first failure.
pub const WINDOW: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy)]
struct Window {
    started: Instant,
    failures: u32,
}

impl Window {
    fn is_open(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started) < WINDOW
    }
}

/// Counts failed logins per IP. After [`MAX_FAILURES`] failures inside one
/// window every attempt from that IP is refused until the window ends. A
/// success changes nothing, so it cannot reset any counter. Time is passed
/// in, which keeps the window testable without sleeping.
#[derive(Debug, Default)]
pub struct LoginLimiter {
    windows: Mutex<HashMap<IpAddr, Window>>,
}

impl LoginLimiter {
    /// Whether attempts from `ip` are refused at `now`.
    pub fn is_blocked(&self, ip: IpAddr, now: Instant) -> bool {
        self.lock()
            .get(&ip)
            .is_some_and(|w| w.is_open(now) && w.failures >= MAX_FAILURES)
    }

    /// Records a failed attempt from `ip` at `now`.
    pub fn record_failure(&self, ip: IpAddr, now: Instant) {
        let mut windows = self.lock();

        // Expired windows carry no information; dropping them bounds memory.
        windows.retain(|_, w| w.is_open(now));
        let window = windows.entry(ip).or_insert(Window {
            started: now,
            failures: 0,
        });

        window.failures = window.failures.saturating_add(1);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<IpAddr, Window>> {
        self.windows.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn ip(last: u8) -> IpAddr {
        IpAddr::from([10, 0, 0, last])
    }

    #[test]
    fn blocks_after_five_failures_until_the_window_ends() {
        let limiter = LoginLimiter::default();
        let start = Instant::now();

        for n in 0..MAX_FAILURES {
            assert!(!limiter.is_blocked(ip(1), start));
            limiter.record_failure(ip(1), start + Duration::from_secs(u64::from(n)));
        }

        assert!(limiter.is_blocked(ip(1), start + Duration::from_secs(59)));
        assert!(!limiter.is_blocked(ip(1), start + Duration::from_secs(60)));
    }

    #[test]
    fn failures_of_one_ip_do_not_block_another() {
        let limiter = LoginLimiter::default();
        let now = Instant::now();

        for _ in 0..MAX_FAILURES {
            limiter.record_failure(ip(1), now);
        }

        assert!(limiter.is_blocked(ip(1), now));
        assert!(!limiter.is_blocked(ip(2), now));
    }

    #[test]
    fn a_new_window_starts_after_the_old_one_expires() {
        let limiter = LoginLimiter::default();
        let start = Instant::now();

        for _ in 0..MAX_FAILURES - 1 {
            limiter.record_failure(ip(1), start);
        }

        let later = start + Duration::from_secs(61);

        limiter.record_failure(ip(1), later);

        assert!(!limiter.is_blocked(ip(1), later));
    }
}
