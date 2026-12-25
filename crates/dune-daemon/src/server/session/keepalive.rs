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

impl Keepalive {
    /// The `hello` deadline and the ping timer of a session starting now;
    /// the first ping goes out one interval from now.
    pub(super) fn start(&self) -> (Instant, Interval) {
        let now = Instant::now();
        let mut pings = tokio::time::interval_at(now + self.ping_interval, self.ping_interval);

        pings.set_missed_tick_behavior(MissedTickBehavior::Delay);

        (now + self.hello_timeout, pings)
    }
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

        match self.socket.send(Message::Ping(Bytes::new())).await {
            Ok(()) => Step::Continue,
            Err(_) => Step::End,
        }
    }
}
