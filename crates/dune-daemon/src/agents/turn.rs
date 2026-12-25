//! Prompts and turns on a session's task, and permission answers.

use dune_acp::client::AcpError;
use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use dune_proto::{ErrorCode, Reply};
use serde_json::{Value, json};
use tokio::time::Instant;

use super::instructions::instructions;
use super::session::{Actor, Answer, Flow, Inner, Link};
use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

/// Task 12 queues a prompt that arrives during a turn; until then it is refused.
const WORKING: &str = "the session is working; send the prompt when the turn has ended";
const STARTING: &str = "the session is starting";
const EXPIRED: &str = "that permission request expired when the agent's connection ended";
pub(super) const CLOSING: &str = "the session is closing";

pub(super) fn busy(message: &str) -> Failure {
    Failure::new(ErrorCode::Busy, message)
}

fn text_block(text: &str) -> Value {
    json!({"type": "text", "text": text})
}

impl Actor {
    pub(super) async fn on_prompt(
        &mut self,
        app: &SharedState,
        text: Option<String>,
        reply: Answer,
    ) {
        let refusal = match (&self.link, self.closing.is_some()) {
            (_, true) => Some(CLOSING),
            (Link::Connecting, _) => Some(STARTING),
            (Link::Up(_), _) if self.turn.is_some() => Some(WORKING),
            _ => None,
        };

        if let Some(refusal) = refusal {
            let _ = reply.send(Err(busy(refusal)));

            return;
        }

        if matches!(self.link, Link::Down) {
            return self.begin_connect(app, text, reply).await;
        }

        if let Some(text) = text {
            self.send_prompt(app, text).await;
        }

        let _ = reply.send(Ok(self.session_reply()));
    }

    pub(super) async fn send_prompt(&mut self, app: &SharedState, text: String) {
        let rule = instructions(
            &self.profile.name,
            self.row.project_id.as_deref(),
            &self.row.id,
        );

        let Link::Up(up) = &mut self.link else {
            return;
        };

        let mut blocks = Vec::new();

        if std::mem::take(&mut up.instruct) {
            blocks.push(text_block(&rule));
        }

        blocks.push(text_block(&text));

        let reply = up.client.prompt(&up.acp_id, blocks, json!({}));
        let (generation, inner) = (self.generation, self.inner.clone());

        tokio::spawn(async move {
            let result = reply.await.unwrap_or(Err(AcpError::Exited));
            let _ = inner.send(Inner::TurnDone { generation, result });
        });

        let changes = self.transcript.push_user(text, now_ms(), false);

        self.changed(&changes);
        self.turn = Some(Instant::now());
        self.set_state(app, SessionState::Working, None).await;
    }

    pub(super) async fn on_turn_done(
        &mut self,
        app: &SharedState,
        generation: u64,
        result: Result<Value, AcpError>,
    ) -> Flow {
        if generation != self.generation || self.turn.is_none() {
            return Flow::Stay;
        }

        // The events of the lines before the response are queued already: fold them first.
        if self.drain(app).await == Flow::Exit {
            return Flow::Exit;
        }

        let Some(started) = self.turn else {
            return Flow::Stay;
        };

        match result {
            // The connection is gone; its terminal event ends the session's turn.
            Err(AcpError::Exited | AcpError::Socket(_)) => {}
            Ok(result) => self.end_turn(app, &result, started).await,
            Err(error) => {
                let changes = self.transcript.push_error(error.to_string());

                self.changed(&changes);
                self.end_turn(app, &json!({"stopReason": "error"}), started)
                    .await;
            }
        }

        Flow::Stay
    }

    async fn end_turn(&mut self, app: &SharedState, result: &Value, started: Instant) {
        let secs = u32::try_from(started.elapsed().as_secs()).unwrap_or(u32::MAX);
        let changes = self.transcript.end_turn(result, secs);

        self.changed(&changes);
        self.turn = None;
        self.permissions.clear();
        self.save(app, false).await;
        self.set_state(app, SessionState::Idle, None).await;
    }

    pub(super) async fn answer(
        &mut self,
        app: &SharedState,
        request_id: &str,
        option_id: &str,
    ) -> Result<Reply, Failure> {
        let bad = |message: &str| Failure::new(ErrorCode::BadRequest, message);
        // An agent may reuse a request id: only the latest request with it counts.
        let latest = self
            .transcript
            .items
            .iter()
            .rev()
            .find_map(|item| match item {
                SessionItem::Permission {
                    request_id: asked,
                    options,
                    expired,
                    ..
                } if asked == request_id => Some((options, *expired)),
                _ => None,
            });
        let (Some(id), Link::Up(up)) = (self.permissions.get(request_id), &self.link) else {
            return Err(bad(match latest {
                Some((_, true)) => EXPIRED,
                _ => "no permission request with that id is waiting",
            }));
        };

        let offered =
            latest.is_some_and(|(options, _)| options.iter().any(|option| option.id == option_id));

        if !offered {
            return Err(bad("that option was not offered"));
        }

        let outcome = json!({"outcome": {"outcome": "selected", "optionId": option_id}});

        up.client.respond(id.clone(), outcome);
        self.permissions.remove(request_id);

        let changes = self.transcript.answer_permission(request_id, option_id);

        self.changed(&changes);

        if self.permissions.is_empty() && self.turn.is_some() {
            self.set_state(app, SessionState::Working, None).await;
        }

        Ok(Reply::Ok)
    }
}
