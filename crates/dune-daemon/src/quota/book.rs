//! What the daemon knows about its engine accounts in memory: the last limits snapshot each
//! reported, and which accounts sleep until when (the stored sleeps, loaded at start).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use tokio::sync::Notify;

/// An engine account: the engine's name and the account of the profile.
pub(crate) type Account = (String, String);

/// Never held across an await.
#[derive(Default)]
pub(crate) struct QuotaBook {
    limits: Mutex<HashMap<Account, Value>>,
    /// Sleeping accounts: until when (unix ms, the reset itself, without the wake grace).
    sleeps: Mutex<HashMap<Account, u64>>,
    /// Wakes the clock when a sleep is added.
    changed: Arc<Notify>,
}

fn key(engine: &str, account: &str) -> Account {
    (engine.to_owned(), account.to_owned())
}

impl QuotaBook {
    fn limits_map(&self) -> MutexGuard<'_, HashMap<Account, Value>> {
        self.limits.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn sleeps_map(&self) -> MutexGuard<'_, HashMap<Account, u64>> {
        self.sleeps.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Remembers the latest limits `limits` the account reported.
    pub(crate) fn note_limits(&self, engine: &str, account: &str, limits: Value) {
        self.limits_map().insert(key(engine, account), limits);
    }

    pub(crate) fn limits(&self, engine: &str, account: &str) -> Option<Value> {
        self.limits_map().get(&key(engine, account)).cloned()
    }

    /// Forgets the snapshot: after a wake it describes the window that just ended.
    pub(crate) fn forget_limits(&self, account: &Account) {
        self.limits_map().remove(account);
    }

    /// Puts the account to sleep until `until` (unix ms); a sleep it already has stays when it
    /// ends later. The clock is told.
    pub(crate) fn add_sleep(&self, account: Account, until: u64) {
        let mut sleeps = self.sleeps_map();
        let kept = sleeps.get(&account).copied().unwrap_or(0).max(until);

        sleeps.insert(account, kept);
        drop(sleeps);
        self.changed.notify_one();
    }

    /// Until when the account sleeps (unix ms), if it does.
    pub(crate) fn sleeping(&self, engine: &str, account: &str) -> Option<u64> {
        self.sleeps_map().get(&key(engine, account)).copied()
    }

    /// Removes and returns the accounts whose sleep and `grace_ms` are over at `now` (unix ms),
    /// each with the `until` that was due.
    pub(crate) fn take_due(&self, now: u64, grace_ms: u64) -> Vec<(Account, u64)> {
        let mut sleeps = self.sleeps_map();
        let due: Vec<(Account, u64)> = sleeps
            .iter()
            .filter(|(_, until)| until.saturating_add(grace_ms) <= now)
            .map(|(account, until)| (account.clone(), *until))
            .collect();

        for (account, _) in &due {
            sleeps.remove(account);
        }

        due
    }

    /// When the first sleep ends, wake grace included (unix ms).
    pub(crate) fn next_due(&self, grace_ms: u64) -> Option<u64> {
        let first = self.sleeps_map().values().min().copied();

        first.map(|until| until.saturating_add(grace_ms))
    }

    /// Notified when a sleep is added; the clock holds it instead of the state, so a stopped
    /// server is not kept alive by its wait.
    pub(crate) fn notifier(&self) -> Arc<Notify> {
        Arc::clone(&self.changed)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn account() -> Account {
        ("claude-code".to_owned(), "work".to_owned())
    }

    #[test]
    fn the_latest_limits_of_an_account_are_kept() {
        let book = QuotaBook::default();

        book.note_limits("claude-code", "work", json!({"status": "allowed"}));
        book.note_limits("claude-code", "work", json!({"status": "rejected"}));

        assert_eq!(
            book.limits("claude-code", "work"),
            Some(json!({"status": "rejected"}))
        );
        assert_eq!(book.limits("claude-code", "other"), None);

        book.forget_limits(&account());

        assert_eq!(book.limits("claude-code", "work"), None);
    }

    #[test]
    fn a_sleep_ends_after_its_grace_and_a_later_one_wins() {
        let book = QuotaBook::default();

        book.add_sleep(account(), 5_000);
        book.add_sleep(account(), 3_000);

        assert_eq!(book.sleeping("claude-code", "work"), Some(5_000));
        assert_eq!(book.next_due(2_000), Some(7_000));
        assert!(book.take_due(6_999, 2_000).is_empty());
        assert_eq!(book.take_due(7_000, 2_000), vec![(account(), 5_000)]);
        assert_eq!(book.sleeping("claude-code", "work"), None);
        assert_eq!(book.next_due(0), None);
    }
}
