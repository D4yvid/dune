//! Token buckets: a burst of requests, then a steady refill rate.

use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::table::{MAX_ENTRIES, ROOM_EVERY, Table};

/// Size and refill speed of a bucket. Both are at least 1 when they come
/// from the command line; smaller values are treated as 1 by the math.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    /// Tokens a full bucket holds: requests allowed back to back.
    pub burst: u32,
    /// Tokens added per second.
    pub per_sec: u32,
}

impl Rate {
    fn burst(self) -> f64 {
        f64::from(self.burst)
    }

    fn per_sec(self) -> f64 {
        f64::from(self.per_sec.max(1))
    }
}

/// One bucket. Time is passed in, which keeps it testable without sleeping.
#[derive(Debug, Clone, Copy)]
pub struct TokenBucket {
    tokens: f64,
    updated: Instant,
}

impl TokenBucket {
    /// A full bucket.
    #[must_use]
    pub fn full(rate: Rate, now: Instant) -> TokenBucket {
        TokenBucket {
            tokens: rate.burst(),
            updated: now,
        }
    }

    /// Takes one token, or returns how long until one is available.
    pub fn try_take(&mut self, rate: Rate, now: Instant) -> Result<(), Duration> {
        self.refill(rate, now);

        if self.tokens >= 1.0 {
            self.tokens -= 1.0;

            return Ok(());
        }

        let wait = (1.0 - self.tokens) / rate.per_sec();

        Err(Duration::try_from_secs_f64(wait).unwrap_or(Duration::MAX))
    }

    fn refill(&mut self, rate: Rate, now: Instant) {
        let elapsed = now.saturating_duration_since(self.updated).as_secs_f64();

        self.tokens = elapsed
            .mul_add(rate.per_sec(), self.tokens)
            .min(rate.burst());
        self.updated = self.updated.max(now);
    }

    fn is_full(mut self, rate: Rate, now: Instant) -> bool {
        self.refill(rate, now);

        self.tokens >= rate.burst()
    }
}

/// One bucket per client IP. Buckets that refilled completely carry no
/// information, so they are dropped on an interval; at most a fixed number
/// of IPs is tracked (see [`super::table`]).
#[derive(Debug)]
pub struct KeyedBuckets {
    rate: Rate,
    inner: Mutex<Table<TokenBucket>>,
}

impl KeyedBuckets {
    #[must_use]
    pub fn new(rate: Rate) -> KeyedBuckets {
        KeyedBuckets::with_capacity(rate, MAX_ENTRIES)
    }

    /// Like [`KeyedBuckets::new`], keeping at most `capacity` buckets.
    #[must_use]
    pub fn with_capacity(rate: Rate, capacity: usize) -> KeyedBuckets {
        KeyedBuckets {
            rate,
            inner: Mutex::new(Table::new(capacity)),
        }
    }

    /// Takes a token from the bucket of `ip`, or returns how long to wait.
    pub fn check(&self, ip: IpAddr, now: Instant) -> Result<(), Duration> {
        let rate = self.rate;
        let mut inner = self.lock();

        inner
            .entry(
                ip,
                now,
                || TokenBucket::full(rate, now),
                |bucket| bucket.is_full(rate, now),
            )
            .ok_or(ROOM_EVERY)?
            .try_take(rate, now)
    }

    /// Number of buckets currently kept.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    /// Whether no bucket is kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn lock(&self) -> MutexGuard<'_, Table<TokenBucket>> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whole seconds to put in `Retry-After`: rounded up, at least 1.
#[must_use]
pub fn retry_after_secs(wait: Duration) -> u64 {
    let rounded_up = wait
        .as_secs()
        .saturating_add(u64::from(wait.subsec_nanos() > 0));

    rounded_up.max(1)
}

#[cfg(test)]
mod tests {
    use super::super::table::SWEEP_EVERY;
    use super::*;

    const RATE: Rate = Rate {
        burst: 3,
        per_sec: 2,
    };

    fn ip(last: u8) -> IpAddr {
        IpAddr::from([10, 0, 0, last])
    }

    #[test]
    fn a_full_bucket_allows_the_burst_then_refuses() {
        let now = Instant::now();
        let mut bucket = TokenBucket::full(RATE, now);

        for _ in 0..3 {
            assert!(bucket.try_take(RATE, now).is_ok());
        }

        assert_eq!(bucket.try_take(RATE, now), Err(Duration::from_millis(500)));
    }

    #[test]
    fn tokens_refill_at_the_rate_up_to_the_burst() {
        let start = Instant::now();
        let mut bucket = TokenBucket::full(RATE, start);

        for _ in 0..3 {
            bucket.try_take(RATE, start).unwrap();
        }

        let later = start + Duration::from_millis(500);

        assert!(bucket.try_take(RATE, later).is_ok());
        assert!(bucket.try_take(RATE, later).is_err());

        let much_later = later + Duration::from_secs(60);

        for _ in 0..3 {
            assert!(bucket.try_take(RATE, much_later).is_ok());
        }
        assert!(bucket.try_take(RATE, much_later).is_err());
    }

    #[test]
    fn keyed_buckets_are_independent_per_ip() {
        let buckets = KeyedBuckets::new(RATE);
        let now = Instant::now();

        for _ in 0..3 {
            buckets.check(ip(1), now).unwrap();
        }

        assert!(buckets.check(ip(1), now).is_err());
        assert!(buckets.check(ip(2), now).is_ok());
    }

    #[test]
    fn full_idle_buckets_are_dropped_on_a_later_access() {
        let buckets = KeyedBuckets::new(RATE);
        let start = Instant::now();

        buckets.check(ip(1), start).unwrap();
        buckets.check(ip(2), start).unwrap();
        assert_eq!(buckets.len(), 2);

        buckets.check(ip(3), start + SWEEP_EVERY).unwrap();

        assert_eq!(buckets.len(), 1);
    }

    #[test]
    fn buckets_still_refilling_are_kept() {
        let rate = Rate {
            burst: 100,
            per_sec: 1,
        };

        let buckets = KeyedBuckets::new(rate);
        let start = Instant::now();

        // 80 tokens spent; 60 seconds refill only 60 of them.
        for _ in 0..80 {
            buckets.check(ip(1), start).unwrap();
        }
        buckets.check(ip(2), start + SWEEP_EVERY).unwrap();

        assert_eq!(buckets.len(), 2);
    }

    #[test]
    fn a_full_table_refuses_new_clients_while_every_bucket_is_busy() {
        let buckets = KeyedBuckets::with_capacity(RATE, 2);
        let start = Instant::now();

        buckets.check(ip(1), start).unwrap();
        buckets.check(ip(2), start).unwrap();

        assert!(buckets.check(ip(3), start).is_err());
        assert!(buckets.check(ip(1), start).is_ok());

        // Bucket 1 is empty, bucket 2 refills completely: it makes room.
        buckets.check(ip(1), start).unwrap();
        let later = start + Duration::from_secs(1);

        assert!(buckets.check(ip(3), later).is_ok());
        assert_eq!(buckets.len(), 2);
    }

    #[test]
    fn retry_after_rounds_up_to_whole_seconds() {
        assert_eq!(retry_after_secs(Duration::ZERO), 1);
        assert_eq!(retry_after_secs(Duration::from_millis(500)), 1);
        assert_eq!(retry_after_secs(Duration::from_secs(2)), 2);
        assert_eq!(retry_after_secs(Duration::from_millis(2001)), 3);
    }
}
