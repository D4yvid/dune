//! The handshake (`hello` answered by `welcome` and the backlog) and live
//! hub events of a session.

use dune_proto::{Envelope, ErrorCode, Event, Hello, PROTOCOL_MAX, PROTOCOL_MIN, Welcome};
use tokio::sync::broadcast::error::RecvError;

use super::socket::encoded;
use super::{CLOSE_POLICY, Session, Step, direct, error_event};
use crate::hub::Backlog;

impl Session {
    /// Sends an error and closes with a policy violation.
    pub(super) async fn refuse(&mut self, code: ErrorCode, message: &str) -> Step {
        match self.send(&direct(error_event(None, code, message))).await {
            Step::Continue => Step::Close(CLOSE_POLICY, "handshake failed"),
            other => other,
        }
    }

    pub(super) async fn greet(&mut self, hello: Hello) -> Step {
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

        let mut step = match encoded(serde_json::to_string(&welcome)) {
            Ok(text) => self.send_text(text).await,
            Err(step) => step,
        };

        match subscription.backlog {
            Backlog::Replay(envelopes) => {
                for envelope in envelopes {
                    if step == Step::Continue {
                        self.last_seq = envelope.seq;
                        step = self.send(&envelope).await;
                    }
                }
            }
            Backlog::Resync { head_seq } => {
                self.last_seq = head_seq;

                if step == Step::Continue {
                    step = self.send(&direct(Event::Resync { head_seq })).await;
                }
            }
        }

        step
    }

    pub(super) async fn on_live(&mut self, live: Result<Envelope, RecvError>) -> Step {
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
}
