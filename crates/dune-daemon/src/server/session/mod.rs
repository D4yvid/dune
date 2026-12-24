//! One WebSocket session: the `hello` handshake, then commands from the
//! client and hub events to it, until either side closes or the device is
//! revoked.

use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, WebSocket};
use dune_proto::{
    ClientFrame, ENVELOPE_VERSION, Envelope, ErrorCode, ErrorData, Event, Hello, PROTOCOL_MAX,
    PROTOCOL_MIN, Welcome, decode_client, encode_envelope,
};
use dune_store::devices;
use tokio::sync::broadcast::{self, error::RecvError};

use super::SharedState;
use super::commands;
use super::connections::Registration;
use super::ws::MAX_MESSAGE;
use crate::hub::{Backlog, now_ms};

/// Policy violation: bad handshake or revoked device.
const CLOSE_POLICY: u16 = 1008;
/// Message too big.
const CLOSE_TOO_BIG: u16 = 1009;
/// How long to wait for the client's close reply before dropping.
const CLOSE_GRACE: Duration = Duration::from_secs(1);

enum Input {
    Revoked,
    Frame(Option<Result<Message, axum::Error>>),
    Live(Result<Envelope, RecvError>),
}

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
}

pub(crate) async fn run(
    socket: WebSocket,
    state: SharedState,
    device_id: String,
    token_hash: String,
) {
    let registration = state.connections.register(&device_id);
    let mut session = Session {
        socket,
        state,
        registration,
        live: None,
        last_seq: 0,
    };

    // Registered first, checked second: a revoke racing with this upgrade
    // either shows up here or signals the registration.
    let step = if session.device_is_valid(&token_hash) {
        session.serve().await
    } else {
        Step::Close(CLOSE_POLICY, "device revoked")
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

async fn recv_live(
    live: Option<&mut broadcast::Receiver<Envelope>>,
) -> Result<Envelope, RecvError> {
    match live {
        Some(live) => live.recv().await,
        None => std::future::pending().await,
    }
}

impl Session {
    fn device_is_valid(&self, token_hash: &str) -> bool {
        let found = self
            .state
            .store
            .reader()
            .and_then(|reader| devices::device_by_token_hash(&reader, token_hash));

        matches!(found, Ok(Some(device)) if device.id == self.registration.device_id())
    }

    async fn serve(&mut self) -> Step {
        loop {
            let input = tokio::select! {
                biased;
                _ = &mut self.registration.revoked => Input::Revoked,
                frame = self.socket.recv() => Input::Frame(frame),
                live = recv_live(self.live.as_mut()) => Input::Live(live),
            };
            let step = match input {
                Input::Revoked => Step::Close(CLOSE_POLICY, "device revoked"),
                Input::Frame(frame) => self.on_frame(frame).await,
                Input::Live(live) => self.on_live(live).await,
            };

            if !matches!(step, Step::Continue) {
                return step;
            }
        }
    }

    async fn finish(mut self, step: Step) {
        let Step::Close(code, reason) = step else {
            return;
        };
        let frame = CloseFrame {
            code,
            reason: reason.into(),
        };

        tracing::debug!(device_id = %self.registration.device_id(), code, reason, "closing websocket");

        if self.socket.send(Message::Close(Some(frame))).await.is_err() {
            return;
        }

        // Read until the client's close reply so the close frame is not lost
        // to a reset caused by unread data.
        let _ = tokio::time::timeout(CLOSE_GRACE, async {
            while let Some(Ok(message)) = self.socket.recv().await {
                if matches!(message, Message::Close(_)) {
                    break;
                }
            }
        })
        .await;
    }

    async fn on_frame(&mut self, frame: Option<Result<Message, axum::Error>>) -> Step {
        match frame {
            Some(Ok(Message::Close(_))) => Step::End,
            // Includes messages over the library limit: the peer is still
            // sending, so a close frame would be lost to the reset anyway.
            None | Some(Err(_)) => Step::End,
            Some(Ok(Message::Text(text))) if text.len() > MAX_MESSAGE => {
                Step::Close(CLOSE_TOO_BIG, "message too big")
            }
            Some(Ok(Message::Text(text))) => self.on_text(text.as_str()).await,
            Some(Ok(Message::Binary(_))) => {
                let event = error_event(
                    None,
                    ErrorCode::BadRequest,
                    "binary frames are not accepted",
                );

                self.send(&direct(event)).await
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_))) => Step::Continue,
        }
    }

    async fn on_text(&mut self, text: &str) -> Step {
        let decoded = decode_client(text);

        if self.live.is_none() {
            return match decoded {
                Ok(ClientFrame::Hello(hello)) => self.greet(hello).await,
                _ => {
                    self.refuse(ErrorCode::BadRequest, "the first frame must be hello")
                        .await
                }
            };
        }

        let event = match decoded {
            Ok(ClientFrame::Command(frame)) => commands::handle(&self.state, frame).await,
            Ok(ClientFrame::Hello(_)) => {
                error_event(None, ErrorCode::BadRequest, "hello was already sent")
            }
            Err(err) => error_event(
                err.command_id().map(str::to_owned),
                ErrorCode::BadRequest,
                &err.to_string(),
            ),
        };

        self.send(&direct(event)).await
    }

    /// Sends an error and closes with a policy violation.
    async fn refuse(&mut self, code: ErrorCode, message: &str) -> Step {
        match self.send(&direct(error_event(None, code, message))).await {
            Step::Continue => Step::Close(CLOSE_POLICY, "handshake failed"),
            other => other,
        }
    }

    async fn greet(&mut self, hello: Hello) -> Step {
        if !(PROTOCOL_MIN..=PROTOCOL_MAX).contains(&hello.protocol) {
            return self
                .refuse(
                    ErrorCode::UnsupportedProtocol,
                    "unsupported protocol version",
                )
                .await;
        }

        let hub = &self.state.hub;
        let subscription = hub.resume(hello.resume_from, hello.resume_run.as_deref());
        let welcome = Welcome {
            protocol_min: PROTOCOL_MIN,
            protocol_max: PROTOCOL_MAX,
            head_seq: subscription.head_seq,
            server_version: env!("CARGO_PKG_VERSION").to_owned(),
            fixtures: self.state.fixtures.is_some(),
            run_id: hub.run_id().to_owned(),
        };

        self.live = Some(subscription.live);
        let mut step = self
            .send_text(serde_json::to_string(&welcome).unwrap_or_default())
            .await;

        match subscription.backlog {
            Backlog::Replay(envelopes) => {
                for envelope in envelopes {
                    if matches!(step, Step::Continue) {
                        self.last_seq = envelope.seq;
                        step = self.send(&envelope).await;
                    }
                }
            }
            Backlog::Resync { head_seq } => {
                self.last_seq = head_seq;

                if matches!(step, Step::Continue) {
                    step = self.send(&direct(Event::Resync { head_seq })).await;
                }
            }
        }

        step
    }

    async fn on_live(&mut self, live: Result<Envelope, RecvError>) -> Step {
        match live {
            Ok(envelope) if envelope.seq <= self.last_seq => Step::Continue,
            Ok(envelope) => self.send(&envelope).await,
            Err(RecvError::Lagged(_)) => {
                // Too far behind: skip to the tail and let the client reload.
                // The new receiver and its head come from one locked read, so
                // no event falls between them.
                let fresh = self.state.hub.subscribe(None);
                let head_seq = fresh.head_seq;

                self.live = Some(fresh.live);
                self.last_seq = head_seq;
                self.send(&direct(Event::Resync { head_seq })).await
            }
            Err(RecvError::Closed) => Step::End,
        }
    }

    async fn send(&mut self, envelope: &Envelope) -> Step {
        self.send_text(encode_envelope(envelope)).await
    }

    async fn send_text(&mut self, text: String) -> Step {
        match self.socket.send(Message::Text(text.into())).await {
            Ok(()) => Step::Continue,
            Err(_) => Step::End,
        }
    }
}
