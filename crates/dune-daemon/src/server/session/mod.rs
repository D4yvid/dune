//! One WebSocket session: the `hello` handshake, then commands from the
//! client and hub events to it, until either side closes, the device is
//! revoked, the connection goes quiet or the server shuts down.

mod frames;
mod greet;
mod keepalive;

use std::time::{Duration, Instant};

use axum::extract::ws::{CloseFrame, Message, WebSocket};
use dune_proto::{ENVELOPE_VERSION, Envelope, ErrorCode, ErrorData, Event, try_encode_envelope};
use dune_store::devices;
use tokio::sync::OwnedSemaphorePermit;
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::sync::watch;
use tokio::time::Interval;

use super::SharedState;
use super::connections::Registration;
use crate::hub::now_ms;
use crate::limits::CommandLimiter;
pub(crate) use keepalive::Keepalive;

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
        _slot: slot,
    };

    // Registered first, checked second: a revoke racing with this upgrade
    // either shows up here or signals the registration.
    let step = if session.device_is_valid(token_hash).await {
        session.serve().await
    } else {
        Step::Close(CLOSE_POLICY, "device revoked")
    };

    session.finish(step).await;
}

/// Sends a close frame, then reads until the client's close reply so the
/// frame is not lost to a reset caused by unread data.
async fn close(socket: &mut WebSocket, code: u16, reason: &'static str) {
    let frame = CloseFrame {
        code,
        reason: reason.into(),
    };

    if socket.send(Message::Close(Some(frame))).await.is_err() {
        return;
    }

    let _ = tokio::time::timeout(CLOSE_GRACE, async {
        while let Some(Ok(message)) = socket.recv().await {
            if matches!(message, Message::Close(_)) {
                break;
            }
        }
    })
    .await;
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

/// The encoded text, or the step that closes the session (1011) when the
/// server cannot encode what it meant to send.
fn encoded<E: std::fmt::Display>(result: Result<String, E>) -> Result<String, Step> {
    result.map_err(|err| {
        tracing::error!(error = %err, "cannot encode a websocket frame");

        Step::Close(CLOSE_INTERNAL, "internal error")
    })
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
    async fn device_is_valid(&mut self, token_hash: String) -> bool {
        let found = self
            .state
            .read(move |reader| devices::device_by_token_hash(reader, &token_hash))
            .await;

        matches!(found, Ok(Some(device)) if device.id == self.registration.device_id())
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
            };
            let step = match input {
                Input::Revoked => Step::Close(CLOSE_POLICY, "device revoked"),
                Input::GoingAway => Step::Close(CLOSE_GOING_AWAY, "server shutting down"),
                Input::HelloTimeout => Step::Close(CLOSE_POLICY, "no hello in time"),
                Input::Ping => self.on_ping_tick().await,
                Input::Frame(frame) => self.on_frame(frame).await,
                Input::Live(live) => self.on_live(live).await,
            };

            if step != Step::Continue {
                return step;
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

    async fn send(&mut self, envelope: &Envelope) -> Step {
        match encoded(try_encode_envelope(envelope)) {
            Ok(text) => self.send_text(text).await,
            Err(step) => step,
        }
    }

    async fn send_text(&mut self, text: String) -> Step {
        match self.socket.send(Message::Text(text.into())).await {
            Ok(()) => Step::Continue,
            Err(_) => Step::End,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_encode_error_closes_with_1011() {
        let failed: Result<String, &str> = Err("not encodable");

        assert_eq!(
            encoded(failed),
            Err(Step::Close(CLOSE_INTERNAL, "internal error"))
        );
        assert_eq!(encoded::<&str>(Ok("{}".into())), Ok("{}".into()));
    }
}
