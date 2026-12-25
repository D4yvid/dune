//! Frames from the client: the handshake, commands and control frames, all
//! paid for from the connection's command bucket.

use std::sync::Arc;
use std::time::Instant;

use axum::extract::ws::Message;
use dune_proto::{ClientFrame, ErrorCode, WireError, decode_client};

use super::super::commands;
use super::super::ws::MAX_MESSAGE;
use super::detach::detached;
use super::{CLOSE_POLICY, CLOSE_TOO_BIG, Session, Step, direct, error_event};
use crate::limits::Verdict;

/// The command id of a decoded frame, when it has one.
fn frame_id(decoded: &Result<ClientFrame, WireError>) -> Option<String> {
    match decoded {
        Ok(ClientFrame::Command(frame)) => Some(frame.id.clone()),
        Ok(ClientFrame::Hello(_)) => None,
        Err(err) => err.command_id().map(str::to_owned),
    }
}

impl Session {
    pub(super) async fn on_frame(&mut self, frame: Option<Result<Message, axum::Error>>) -> Step {
        match frame {
            Some(Ok(Message::Close(_))) => Step::End,
            // Includes frames over the library limit: the peer is still
            // sending, so a close frame would be lost to the reset anyway.
            None | Some(Err(_)) => Step::End,
            Some(Ok(Message::Text(text))) if text.len() > MAX_MESSAGE => {
                Step::Close(CLOSE_TOO_BIG, "message too big")
            }
            Some(Ok(Message::Text(text))) => self.on_text(text.as_str()).await,
            Some(Ok(Message::Binary(_))) => {
                if let Some(step) = self.throttle(None).await {
                    return step;
                }

                let event = error_event(
                    None,
                    ErrorCode::BadRequest,
                    "binary frames are not accepted",
                );

                self.send(&direct(event)).await
            }
            Some(Ok(Message::Ping(_))) => self.throttle_control(),
            Some(Ok(Message::Pong(_))) => {
                self.unanswered = 0;

                self.throttle_control()
            }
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

        if let Some(step) = self.throttle(frame_id(&decoded)).await {
            return step;
        }

        let event = match decoded {
            Ok(ClientFrame::Command(frame)) if commands::waits(&frame.command) => {
                let (state, id) = (Arc::clone(&self.state), frame.id.clone());
                let command = async move { commands::handle(&state, frame).await };

                self.running.spawn(detached(id, command));

                return Step::Continue;
            }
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

    /// Spends a command token: `None` to go on, or the step that answers a
    /// command over the limit (an error, or a close when flooding).
    async fn throttle(&mut self, id: Option<String>) -> Option<Step> {
        match self.commands.check(Instant::now()) {
            Verdict::Allow => None,
            Verdict::Reject => {
                let event = error_event(id, ErrorCode::RateLimited, "too many commands");

                Some(self.send(&direct(event)).await)
            }
            Verdict::Close => Some(self.flooded()),
        }
    }

    /// Spends a command token for a ping or pong. One over the limit gets no
    /// error event (an error per frame would feed the flood), but still
    /// counts toward the close. The library answers every ping with a pong
    /// on its own, over the limit or not.
    fn throttle_control(&mut self) -> Step {
        match self.commands.check(Instant::now()) {
            Verdict::Allow | Verdict::Reject => Step::Continue,
            Verdict::Close => self.flooded(),
        }
    }

    fn flooded(&self) -> Step {
        tracing::warn!(device_id = %self.registration.device_id(), "closing websocket: frame flood");

        Step::Close(CLOSE_POLICY, "too many commands")
    }
}
