//! Writing to the client: encoding, write deadlines and the close
//! handshake.

use axum::extract::ws::{CloseFrame, Message, WebSocket};
use dune_proto::{Envelope, try_encode_envelope};

use super::{CLOSE_GRACE, CLOSE_INTERNAL, Session, Step};

/// Sends a close frame, then reads until the client's close reply so the
/// frame is not lost to a reset caused by unread data.
pub(super) async fn close(socket: &mut WebSocket, code: u16, reason: &'static str) {
    let frame = CloseFrame {
        code,
        reason: reason.into(),
    };

    // A peer that stopped reading must not hold the session (and its slot).
    let sent = tokio::time::timeout(CLOSE_GRACE, socket.send(Message::Close(Some(frame)))).await;

    if !matches!(sent, Ok(Ok(()))) {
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

/// The encoded text, or the step that closes the session (1011) when the
/// server cannot encode what it meant to send.
pub(super) fn encoded<E: std::fmt::Display>(result: Result<String, E>) -> Result<String, Step> {
    result.map_err(|err| {
        tracing::error!(error = %err, "cannot encode a websocket frame");

        Step::Close(CLOSE_INTERNAL, "internal error")
    })
}

impl Session {
    pub(super) async fn send(&mut self, envelope: &Envelope) -> Step {
        match encoded(try_encode_envelope(envelope)) {
            Ok(text) => self.send_text(text).await,
            Err(step) => step,
        }
    }

    pub(super) async fn send_text(&mut self, text: String) -> Step {
        self.write(Message::Text(text.into())).await
    }

    /// Writes one frame. A peer that stops reading fills the socket buffers;
    /// a write that does not finish within the write limit ends the session
    /// so its slot and registration are freed.
    pub(super) async fn write(&mut self, message: Message) -> Step {
        let limit = self.state.keepalive.write_limit();

        match tokio::time::timeout(limit, self.socket.send(message)).await {
            Ok(Ok(())) => Step::Continue,
            Ok(Err(_)) => Step::End,
            Err(_) => {
                tracing::info!(
                    device_id = %self.registration.device_id(),
                    "dropping websocket: the peer stopped reading"
                );

                Step::End
            }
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
