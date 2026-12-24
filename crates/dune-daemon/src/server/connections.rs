//! Registry of open WebSocket connections per device, so revoking a device
//! closes its live sockets at once.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::oneshot;

#[derive(Debug, Default)]
struct Inner {
    next_id: u64,
    by_device: HashMap<String, HashMap<u64, oneshot::Sender<()>>>,
}

/// Cheaply cloneable handle to the registry.
#[derive(Debug, Clone, Default)]
pub(crate) struct Connections {
    inner: Arc<Mutex<Inner>>,
}

/// A registered connection. `revoked` resolves when its device is revoked;
/// dropping the registration removes it from the registry.
#[derive(Debug)]
pub(crate) struct Registration {
    pub revoked: oneshot::Receiver<()>,
    guard: Guard,
}

#[derive(Debug)]
struct Guard {
    connections: Connections,
    device_id: String,
    id: u64,
}

impl Connections {
    /// Registers a connection authenticated as `device_id`.
    pub(crate) fn register(&self, device_id: &str) -> Registration {
        let (tx, revoked) = oneshot::channel();
        let mut inner = self.lock();
        let id = inner.next_id;

        inner.next_id += 1;
        inner
            .by_device
            .entry(device_id.to_owned())
            .or_default()
            .insert(id, tx);

        Registration {
            revoked,
            guard: Guard {
                connections: self.clone(),
                device_id: device_id.to_owned(),
                id,
            },
        }
    }

    /// Signals every open connection of `device_id` to close; returns how
    /// many there were.
    pub(crate) fn revoke(&self, device_id: &str) -> usize {
        let senders = self.lock().by_device.remove(device_id).unwrap_or_default();
        let count = senders.len();

        for sender in senders.into_values() {
            // The receiver may already be gone if the socket just closed.
            let _ = sender.send(());
        }

        count
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Registration {
    /// The device this connection is authenticated as.
    pub(crate) fn device_id(&self) -> &str {
        &self.guard.device_id
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let mut inner = self.connections.lock();

        if let Some(open) = inner.by_device.get_mut(&self.device_id) {
            open.remove(&self.id);

            if open.is_empty() {
                inner.by_device.remove(&self.device_id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revoke_signals_only_that_device() {
        let connections = Connections::default();
        let mut a1 = connections.register("a");
        let mut a2 = connections.register("a");
        let mut b = connections.register("b");

        assert_eq!(connections.revoke("a"), 2);
        assert!(a1.revoked.try_recv().is_ok());
        assert!(a2.revoked.try_recv().is_ok());
        assert!(b.revoked.try_recv().is_err());
    }

    #[test]
    fn dropped_registrations_are_removed() {
        let connections = Connections::default();

        drop(connections.register("a"));

        assert_eq!(connections.revoke("a"), 0);
    }
}
