//! One WebSocket session: the `hello` handshake, then commands from the
//! client and hub events to it, until either side closes, the device is
//! revoked, the connection goes quiet or the server shuts down.

mod detach;
mod frames;
mod greet;
mod keepalive;
mod socket;

use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket};
use dune_proto::{ENVELOPE_VERSION, Envelope, ErrorCode, ErrorData, Event};
use dune_store::devices::{self, DeviceRow};
use tokio::sync::OwnedSemaphorePermit;
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::sync::watch;
use tokio::task::{JoinError, JoinSet};
use tokio::time::Interval;

use super::SharedState;
use super::connections::Registration;
use crate::hub::now_ms;
use crate::limits::CommandLimiter;
pub(crate) use keepalive::Keepalive;
use socket::close;

/// Going away: the server is shutting down.
const CLOSE_GOING_AWAY: u16 = 1001;
/// Policy violation: bad or missing handshake, revoked device, flooding.
const CLOSE_POLICY: u16 = 1008;
/// Message too big.
const CLOSE_TOO_BIG: u16 = 1009;
/// Internal error: the server could not encode a frame.
const CLOSE_INTERNAL: u16 = 1011;
/// Try again later: the device has too many sessions open.
const CLOSE_TRY_LATER: u16 = 1013;
/// How long to wait for the client's close reply before dropping.
const CLOSE_GRACE: Duration = Duration::from_secs(1);

enum Input {
    Revoked,
    GoingAway,
    HelloTimeout,
    Ping,
    Frame(Option<Result<Message, axum::Error>>),
    Live(Result<Envelope, RecvError>),
    /// A command that ran off the loop finished.
    Done(Result<Event, JoinError>),
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Continue,
    /// Stop without a close frame (the peer is gone).
    End,
    /// Send a close frame and wait briefly for the reply.
    Close(u16, &'static str),
}

struct Session {
    socket: WebSocket,
    state: SharedState,
    registration: Registration,
    /// `Some` once the handshake is done.
    live: Option<broadcast::Receiver<Envelope>>,
    /// Live envelopes up to this sequence were already sent.
    last_seq: u64,
    commands: CommandLimiter,
    going_away: watch::Receiver<bool>,
    /// When the client must have sent `hello`.
    hello_by: tokio::time::Instant,
    pings: Interval,
    /// Pings sent since the last pong.
    unanswered: u32,
    /// Answers of commands that may wait long, running off the loop. The commands themselves
    /// run detached and finish even when the connection ends first.
    running: JoinSet<Event>,
    /// Holds one of the server's session slots until the session ends.
    _slot: OwnedSemaphorePermit,
}

/// Serves one upgraded socket. `registration` is `None` when the device is
/// at its session cap: the socket is closed with 1013.
pub(crate) async fn run(
    mut socket: WebSocket,
    state: SharedState,
    slot: OwnedSemaphorePermit,
    registration: Option<Registration>,
    token_hash: String,
) {
    let Some(registration) = registration else {
        close(
            &mut socket,
            CLOSE_TRY_LATER,
            "too many sessions for this device",
        )
        .await;

        return;
    };

    let commands = CommandLimiter::new(state.ws_commands, Instant::now());
    let going_away = state.slots.going_away();
    let (hello_by, pings) = state.keepalive.start();
    let mut session = Session {
        socket,
        state,
        registration,
        live: None,
        last_seq: 0,
        commands,
        going_away,
        hello_by,
        pings,
        unanswered: 0,
        running: JoinSet::new(),
        _slot: slot,
    };

    // Registered first, checked second: a revoke racing with this upgrade
    // either shows up here or signals the registration.
    let step = match session.check_device(token_hash).await {
        Step::Continue => session.serve().await,
        refused => refused,
    };

    session.finish(step).await;
}

/// An envelope for the requesting connection only; it carries no sequence.
fn direct(event: Event) -> Envelope {
    Envelope {
        v: ENVELOPE_VERSION,
        seq: 0,
        ts: now_ms(),
        event,
    }
}

fn error_event(id: Option<String>, code: ErrorCode, message: &str) -> Event {
    Event::Error(ErrorData {
        id,
        code,
        message: message.to_owned(),
    })
}

/// The step after re-checking the token: go on, close as revoked (1008), or
/// close as an internal error (1011) when the store could not answer.
fn device_step(found: anyhow::Result<Option<DeviceRow>>, device_id: &str) -> Step {
    match found {
        Ok(Some(device)) if device.id == device_id => Step::Continue,
        Ok(_) => Step::Close(CLOSE_POLICY, "device revoked"),
        Err(err) => {
            tracing::error!(error = %err, "cannot re-check the websocket token");

            Step::Close(CLOSE_INTERNAL, "internal error")
        }
    }
}

async fn recv_live(
    live: Option<&mut broadcast::Receiver<Envelope>>,
) -> Result<Envelope, RecvError> {
    match live {
        Some(live) => live.recv().await,
        None => std::future::pending().await,
    }
}

impl Session {
    /// Re-checks the token after registering: `Continue` while it still
    /// names this device.
    async fn check_device(&mut self, token_hash: String) -> Step {
        let found = self
            .state
            .read(move |reader| devices::device_by_token_hash(reader, &token_hash))
            .await;

        device_step(found, self.registration.device_id())
    }

    async fn serve(&mut self) -> Step {
        loop {
            let input = tokio::select! {
                biased;
                _ = &mut self.registration.revoked => Input::Revoked,
                _ = self.going_away.wait_for(|going| *going) => Input::GoingAway,
                () = keepalive::hello_deadline(self.live.is_none(), self.hello_by) => {
                    Input::HelloTimeout
                }
                _ = self.pings.tick() => Input::Ping,
                frame = self.socket.recv() => Input::Frame(frame),
                live = recv_live(self.live.as_mut()) => Input::Live(live),
                Some(done) = self.running.join_next() => Input::Done(done),
            };

            let step = self.on_input(input).await;

            if step != Step::Continue {
                return step;
            }
        }
    }

    async fn on_input(&mut self, input: Input) -> Step {
        match input {
            Input::Revoked => Step::Close(CLOSE_POLICY, "device revoked"),
            Input::GoingAway => Step::Close(CLOSE_GOING_AWAY, "server shutting down"),
            Input::HelloTimeout => Step::Close(CLOSE_POLICY, "no hello in time"),
            Input::Ping => self.on_ping_tick().await,
            Input::Frame(frame) => self.on_frame(frame).await,
            Input::Live(live) => self.on_live(live).await,
            Input::Done(Ok(event)) => self.send(&direct(event)).await,
            // `detached` answers a failed command itself; only an abort lands here, and the
            // JoinSet aborts nothing before the connection ends.
            Input::Done(Err(error)) => {
                tracing::error!(%error, "a command answer was lost");

                Step::Continue
            }
        }
    }

    async fn finish(mut self, step: Step) {
        let Step::Close(code, reason) = step else {
            return;
        };

        tracing::debug!(device_id = %self.registration.device_id(), code, reason, "closing websocket");
        close(&mut self.socket, code, reason).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str) -> DeviceRow {
        DeviceRow {
            id: id.into(),
            name: "laptop".into(),
            created_at: 1,
            last_seen: None,
        }
    }

    #[test]
    fn the_device_check_tells_revoked_from_a_store_failure() {
        assert_eq!(device_step(Ok(Some(row("a"))), "a"), Step::Continue);
        assert_eq!(
            device_step(Ok(Some(row("b"))), "a"),
            Step::Close(CLOSE_POLICY, "device revoked")
        );
        assert_eq!(
            device_step(Ok(None), "a"),
            Step::Close(CLOSE_POLICY, "device revoked")
        );
        assert_eq!(
            device_step(Err(anyhow::anyhow!("disk gone")), "a"),
            Step::Close(CLOSE_INTERNAL, "internal error")
        );
    }
}
