//! Quota sleep: what the daemon remembers about its accounts' limits and sleeps, and the clock
//! that wakes them. The rules themselves are `dune_core::quota`; what a session does when its
//! account sleeps or wakes is `agents::sleep`.

mod book;
mod clock;

pub(crate) use book::{Account, QuotaBook};
pub(crate) use clock::{QuotaClock, members};

/// The longest a sleep lasts: a reset further out is clamped to this.
pub const MAX_SLEEP_SECS: i64 = 7 * 24 * 60 * 60;

/// The reset `until` (unix seconds) kept within `[now, now + 7 days]`: a reset in the past wakes
/// at once, and an absurd one (a parse gone wrong, or a hostile message) does not park an
/// account for good.
#[must_use]
pub fn clamp_until(until: i64, now: i64) -> i64 {
    until.clamp(now, now.saturating_add(MAX_SLEEP_SECS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reset_in_the_past_wakes_at_once() {
        assert_eq!(clamp_until(100, 1000), 1000);
        assert_eq!(clamp_until(-5, 1000), 1000);
    }

    #[test]
    fn a_reset_beyond_seven_days_is_clamped_to_seven_days() {
        assert_eq!(
            clamp_until(1000 + MAX_SLEEP_SECS + 1, 1000),
            1000 + MAX_SLEEP_SECS
        );
        assert_eq!(clamp_until(i64::MAX, 1000), 1000 + MAX_SLEEP_SECS);
    }

    #[test]
    fn a_reset_within_the_window_is_kept() {
        assert_eq!(clamp_until(1500, 1000), 1500);
        assert_eq!(clamp_until(1000, 1000), 1000);
        assert_eq!(
            clamp_until(1000 + MAX_SLEEP_SECS, 1000),
            1000 + MAX_SLEEP_SECS
        );
    }
}
