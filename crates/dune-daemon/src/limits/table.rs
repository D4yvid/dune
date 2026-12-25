//! A bounded per-client table shared by the limiters: idle entries are swept
//! on an interval, and a full table makes room by sweeping early or refuses
//! new clients.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

/// Entries a limiter keeps at most.
pub const MAX_ENTRIES: usize = 65_536;
/// How often idle entries are dropped.
pub(super) const SWEEP_EVERY: Duration = Duration::from_secs(60);
/// How often a full table may sweep early to make room; a new client that
/// finds the table full and nothing idle is refused for this long.
pub(super) const ROOM_EVERY: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub(super) struct Table<E> {
    entries: HashMap<IpAddr, E>,
    capacity: usize,
    last_sweep: Option<Instant>,
    last_room: Option<Instant>,
}

fn due(last: Option<Instant>, now: Instant, every: Duration) -> bool {
    last.is_none_or(|last| now.saturating_duration_since(last) >= every)
}

impl<E> Table<E> {
    pub(super) fn new(capacity: usize) -> Table<E> {
        Table {
            entries: HashMap::new(),
            capacity,
            last_sweep: None,
            last_room: None,
        }
    }

    /// The entry of `key`, created with `make` when there is room. `None`
    /// when the table is full and no entry is idle (`is_idle` says which
    /// entries carry no information any more).
    pub(super) fn entry(
        &mut self,
        key: IpAddr,
        now: Instant,
        make: impl FnOnce() -> E,
        is_idle: impl Fn(&E) -> bool,
    ) -> Option<&mut E> {
        if due(self.last_sweep, now, SWEEP_EVERY) {
            self.entries.retain(|_, entry| !is_idle(entry));
            self.last_sweep = Some(now);
        }

        if !self.entries.contains_key(&key) && self.entries.len() >= self.capacity {
            if !due(self.last_room, now, ROOM_EVERY) {
                return None;
            }

            self.entries.retain(|_, entry| !is_idle(entry));
            self.last_room = Some(now);

            if self.entries.len() >= self.capacity {
                return None;
            }
        }

        Some(self.entries.entry(key).or_insert_with(make))
    }

    pub(super) fn get_mut(&mut self, key: &IpAddr) -> Option<&mut E> {
        self.entries.get_mut(key)
    }

    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(last: u8) -> IpAddr {
        IpAddr::from([10, 0, 0, last])
    }

    /// Entries are `true` when idle.
    fn insert(table: &mut Table<bool>, key: u8, idle: bool, now: Instant) -> bool {
        table.entry(ip(key), now, || idle, |idle| *idle).is_some()
    }

    #[test]
    fn a_full_table_drops_idle_entries_to_make_room() {
        let start = Instant::now();
        let mut table = Table::new(2);

        assert!(insert(&mut table, 1, true, start));
        assert!(insert(&mut table, 2, false, start));
        assert!(insert(&mut table, 3, false, start));

        assert_eq!(table.len(), 2);
        assert!(table.get_mut(&ip(1)).is_none());
    }

    #[test]
    fn a_full_table_without_idle_entries_refuses_new_keys_only() {
        let start = Instant::now();
        let mut table = Table::new(2);

        insert(&mut table, 1, false, start);
        insert(&mut table, 2, false, start);

        assert!(!insert(&mut table, 3, false, start));
        assert!(insert(&mut table, 1, false, start));
        // Within ROOM_EVERY no second early sweep runs.
        assert!(!insert(&mut table, 3, false, start + ROOM_EVERY / 2));
        assert_eq!(table.len(), 2);
    }

    #[test]
    fn idle_entries_are_swept_on_the_interval() {
        let start = Instant::now();
        let mut table = Table::new(10);

        insert(&mut table, 1, true, start);
        insert(&mut table, 2, true, start + SWEEP_EVERY / 2);
        assert_eq!(table.len(), 2);

        insert(&mut table, 3, false, start + SWEEP_EVERY);

        assert_eq!(table.len(), 1);
    }
}
