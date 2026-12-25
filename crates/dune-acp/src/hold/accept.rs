//! Draining the listener's backlog without spinning on errors.

use std::io;
use std::time::Duration;

/// How long to pause after a failed accept.
pub const ERROR_BACKOFF: Duration = Duration::from_millis(100);

/// Takes connections until none is waiting. After any other error (out of file descriptors or
/// memory) it backs off before returning, so the loop cannot spin on a still-readable listener.
pub fn drain<T>(
    mut accept: impl FnMut() -> io::Result<T>,
    mut serve: impl FnMut(T),
    backoff: Duration,
) {
    loop {
        match accept() {
            Ok(stream) => serve(stream),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return,
            Err(error) => {
                tracing::warn!(%error, "accept failed");
                std::thread::sleep(backoff);

                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn an_accept_error_backs_off_but_would_block_does_not() {
        let backoff = Duration::from_millis(200);
        let mut results = vec![
            Err(io::Error::from_raw_os_error(24)),
            Err(io::ErrorKind::WouldBlock.into()),
        ];
        let started = Instant::now();

        drain(|| results.remove(0), |(): ()| {}, backoff);
        assert!(started.elapsed() >= backoff);

        let mut idle = vec![Err::<(), _>(io::Error::from(io::ErrorKind::WouldBlock))];
        let started = Instant::now();

        drain(|| idle.remove(0), |(): ()| {}, backoff);
        assert!(started.elapsed() < backoff);
    }

    #[test]
    fn connections_are_served_until_none_is_waiting() {
        let mut queue = vec![Ok(1), Ok(2), Err(io::ErrorKind::WouldBlock.into())];
        let mut served = Vec::new();

        drain(|| queue.remove(0), |n| served.push(n), Duration::ZERO);
        assert_eq!(served, [1, 2]);
    }
}
