//! Prompts and turns on a session's task, and permission answers.

use dune_acp::client::AcpError;
use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use dune_proto::{ErrorCode, Reply};
use serde_json::{Value, json};
use tokio::time::Instant;

use super::instructions::instructions;
use super::queue::{cancelled_outcome, queued};
use super::session::{Actor, Answer, Flow, Inner, Link, Turn};
use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

const STOP_IGNORED: &str = "the agent did not end the turn after the stop";
const EXPIRED: &str = "that permission request expired when the agent's connection ended";
pub(super) const CLOSING: &str = "the session is closing";

pub(super) fn busy(message: &str) -> Failure {
    Failure::new(ErrorCode::Busy, message)
}

pub(super) fn text_block(text: &str) -> Value {
    json!({"type": "text", "text": text})
}

impl Actor {
    /// `session.prompt`: sent now when the agent is up and idle, else queued (a session without
    /// an agent brings it up first).
    pub(super) async fn on_prompt(
        &mut self,
        app: &SharedState,
        text: Option<String>,
        reply: Answer,
    ) {
        if self.closing.is_some() {
            let _ = reply.send(Err(busy(CLOSING)));

            return;
        }

        let occupied =
            self.turn.is_some() || matches!(self.link, Link::Connecting | Link::Reattaching);

        match (&self.link, text) {
            // Queued prompts go first: the new one waits behind them.
            (Link::Down, Some(text)) if !self.queue.is_empty() => {
                self.enqueue(app, text).await;

                return self.begin_connect(app, None, reply).await;
            }
            (Link::Down, text) => return self.begin_connect(app, text, reply).await,
            (_, Some(text)) if occupied => self.enqueue(app, text).await,
            (_, Some(text)) => self.send_prompt(app, text).await,
            (_, None) => {}
        }

        let _ = reply.send(Ok(self.session_reply()));
    }

    /// Sends a new prompt: its user item, then the turn.
    pub(super) async fn send_prompt(&mut self, app: &SharedState, text: String) {
        let changes = self.transcript.push_user(text.clone(), now_ms(), false);

        self.changed(&changes);
        self.start_turn(app, text).await;
    }

    /// Starts a turn with `text`, whose user item is in the transcript already.
    pub(super) async fn start_turn(&mut self, app: &SharedState, text: String) {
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
        self.turns += 1;

        let (request, reply) = up.client.prompt_tracked(&up.acp_id, blocks, json!({}));
        let (turn, inner) = (self.turns, self.inner.clone());

        tokio::spawn(async move {
            let result = reply.await.unwrap_or(Err(AcpError::Exited));
            let _ = inner.send(Inner::TurnDone { turn, result });
        });

        self.turn = Some(Turn {
            id: turn,
            started: Instant::now(),
            cancel_by: None,
            request: Some(request),
            steers: Vec::new(),
        });
        // The prompt is stored before its turn's output: a daemon that restarts mid-turn shows it.
        self.save(app, false).await;
        self.set_state(app, SessionState::Working, None).await;
    }

    pub(super) async fn on_turn_done(
        &mut self,
        app: &SharedState,
        turn: u64,
        result: Result<Value, AcpError>,
    ) -> Flow {
        // The turn id alone decides: a response that raced a lost connection still ends its turn
        // (the re-attach replays only the lines after it).
        if !self.turn.as_ref().is_some_and(|running| running.id == turn) {
            return Flow::Stay;
        }

        // The events of the lines before the response are queued already: fold them first.
        if self.drain(app).await == Flow::Exit {
            return Flow::Exit;
        }

        match result {
            // The connection is gone; its terminal event ends the session's turn.
            Err(AcpError::Exited | AcpError::Socket(_)) => {}
            Ok(result) => self.end_turn(app, &result).await,
            Err(error) => {
                let changes = self.transcript.push_error(error.to_string());

                self.changed(&changes);
                self.end_turn(app, &json!({"stopReason": "error"})).await;
            }
        }

        Flow::Stay
    }

    /// Ends the running turn with the prompt response `result`, then sends the next queued
    /// prompt. The single point where a turn ends while the session goes on.
    pub(super) async fn end_turn(&mut self, app: &SharedState, result: &Value) {
        if !self.settle_turn(result) {
            return;
        }

        self.save(app, false).await;
        self.set_state(app, SessionState::Idle, None).await;
        self.pump(app).await;
    }

    /// Ends the running turn in the transcript with `result` (its `TurnEnd`, its tools settled);
    /// `false` without a running turn.
    pub(super) fn settle_turn(&mut self, result: &Value) -> bool {
        let Some(turn) = self.turn.take() else {
            return false;
        };

        let secs = u32::try_from(turn.started.elapsed().as_secs()).unwrap_or(u32::MAX);
        let changes = self.transcript.end_turn(result, secs);

        self.changed(&changes);
        self.permissions.clear();
        // A steer of this turn that the agent never took is still waiting: it is queued.
        for index in turn.steers {
            if let Some(entry) = queued(&self.transcript.items, index) {
                self.queue.push(entry);
            }
        }

        true
    }

    /// `session.stop`: `session/cancel` for the running turn, whose response then ends it. Open
    /// permission requests are answered `cancelled`. An agent that does not end the turn within
    /// the cancel grace has it ended for it. Without a running turn this is a no-op.
    pub(super) async fn on_stop(&mut self, app: &SharedState) {
        let grace = self.timings.cancel_grace;
        let Some(turn) = self.turn.as_mut() else {
            return;
        };

        turn.cancel_by.get_or_insert_with(|| Instant::now() + grace);
        self.cancel(app).await;
    }

    /// Sends the cancel of a stopped turn to the agent, if it is connected.
    pub(super) async fn cancel(&mut self, app: &SharedState) {
        let Link::Up(up) = &self.link else {
            return;
        };

        up.client.cancel(&up.acp_id);

        for (_, id) in self.permissions.drain() {
            up.client.respond(id, cancelled_outcome());
        }

        let changes = self.transcript.expire_permissions();

        self.changed(&changes);
        self.set_state(app, SessionState::Working, None).await;
    }

    /// The cancel grace ran out: the turn ends without the agent's answer.
    pub(super) async fn on_cancel_timeout(&mut self, app: &SharedState) {
        tracing::warn!(session = %self.row.id, "the agent did not answer the cancel");

        let changes = self.transcript.push_error(STOP_IGNORED.to_owned());

        self.changed(&changes);
        self.end_turn(app, &json!({"stopReason": "cancelled"}))
            .await;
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
