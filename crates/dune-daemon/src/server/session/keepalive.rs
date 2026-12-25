//! Liveness of a session: the `hello` deadline and the server's pings, which
//! drop half-open connections that stopped answering.

use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::Message;
use tokio::time::{Instant, Interval, MissedTickBehavior};

use super::{Session, Step};

/// The timing of every session (see [`crate::limits::Limits`]).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Keepalive {
    pub hello_timeout: Duration,
    pub ping_interval: Duration,
    pub missed_pongs: u32,
}

/// Upper bound for every keepalive duration. The CLI caps them at one day
/// already; this also covers values set in code.
const LONGEST: Duration = Duration::from_secs(86_400);

impl Keepalive {
    /// The `hello` deadline and the ping timer of a session starting now;
    /// the first ping goes out one interval from now.
    pub(super) fn start(&self) -> (Instant, Interval) {
        let now = Instant::now();
        let interval = bounded(self.ping_interval);
        let mut pings = tokio::time::interval_at(later(now, interval), interval);

        pings.set_missed_tick_behavior(MissedTickBehavior::Delay);

        (later(now, bounded(self.hello_timeout)), pings)
    }

    /// How long one socket write may take: a ping interval, so a peer that
    /// stopped reading is dropped about as fast as one that went silent.
    pub(super) fn write_limit(&self) -> Duration {
        bounded(self.ping_interval)
    }
}

/// `duration` within 1 ms and [`LONGEST`] (an interval must not be zero).
fn bounded(duration: Duration) -> Duration {
    duration.clamp(Duration::from_millis(1), LONGEST)
}

/// `now + duration`, or `now` plus a day if the clock cannot represent it.
fn later(now: Instant, duration: Duration) -> Instant {
    now.checked_add(duration)
        .or_else(|| now.checked_add(LONGEST))
        .unwrap_or(now)
}

/// Resolves at `deadline` while the handshake is pending, never after it.
pub(super) async fn hello_deadline(pending: bool, deadline: Instant) {
    if pending {
        tokio::time::sleep_until(deadline).await;
    } else {
        std::future::pending::<()>().await;
    }
}

impl Session {
    /// A ping is due: drop the connection when the last pings went
    /// unanswered (the peer is gone), else send another.
    pub(super) async fn on_ping_tick(&mut self) -> Step {
        if self.unanswered >= self.state.keepalive.missed_pongs {
            tracing::info!(
                device_id = %self.registration.device_id(),
                "dropping websocket: pings went unanswered"
            );

            return Step::End;
        }

        self.unanswered += 1;

        self.write(Message::Ping(Bytes::new())).await
    }
}
