//! A global cap on concurrent Argon2 password checks, which are slow and
//! memory hungry on purpose.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// No permit became free in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("too many password checks are running")]
pub struct Busy;

/// Hands out at most `checks` permits; a caller waits up to `wait` for one.
#[derive(Debug)]
pub struct PasswordGate {
    permits: Arc<Semaphore>,
    wait: Duration,
}

impl PasswordGate {
    #[must_use]
    pub fn new(checks: u32, wait: Duration) -> PasswordGate {
        let checks = usize::try_from(checks)
            .unwrap_or(usize::MAX)
            .min(Semaphore::MAX_PERMITS);

        PasswordGate {
            permits: Arc::new(Semaphore::new(checks)),
            wait,
        }
    }

    /// A permit to hold while checking a password. It is owned, so it can
    /// move into the blocking task and stay taken until the check ends even
    /// if the request is cancelled.
    pub async fn enter(&self) -> Result<OwnedSemaphorePermit, Busy> {
        match tokio::time::timeout(self.wait, Arc::clone(&self.permits).acquire_owned()).await {
            Ok(Ok(permit)) => Ok(permit),
            Ok(Err(_)) | Err(_) => Err(Busy),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn refuses_when_every_permit_is_taken_past_the_wait() {
        let gate = PasswordGate::new(2, Duration::from_millis(20));
        let first = gate.enter().await.unwrap();
        let _second = gate.enter().await.unwrap();

        assert_eq!(gate.enter().await.unwrap_err(), Busy);

        drop(first);

        assert!(gate.enter().await.is_ok());
    }

    #[tokio::test]
    async fn waits_for_a_permit_released_within_the_wait() {
        let gate = Arc::new(PasswordGate::new(1, Duration::from_secs(5)));
        let held = gate.enter().await.unwrap();
        let waiter = tokio::spawn({
            let gate = Arc::clone(&gate);
            async move { gate.enter().await.is_ok() }
        });

        tokio::time::sleep(Duration::from_millis(20)).await;
        drop(held);

        assert!(waiter.await.unwrap());
    }
}
