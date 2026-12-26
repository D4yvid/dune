//! Prompts that wait for the running turn: the queue, steering, and draining one queued prompt
//! per turn end.
//!
//! Every queued prompt is also a pending `User` item, so the queue can be rebuilt from the
//! transcript: a task that starts from the store (after an eviction or a restart) queues the
//! pending items again, and nothing queued is lost while the session task is gone.

use std::collections::VecDeque;

use dune_acp::client::AcpError;
use dune_proto::model::transcript::SessionItem;
use serde_json::{Value, json};

use super::session::{Actor, Answer, Inner, Link};
use super::turn::{CLOSING, busy, text_block};
use crate::hub::now_ms;
use crate::server::SharedState;

/// A prompt waiting for the agent: its text and the index of its pending `User` item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Queued {
    pub text: String,
    pub index: usize,
}

/// The queued prompts, first in first out.
#[derive(Debug, Default)]
pub(super) struct PromptQueue(VecDeque<Queued>);

impl PromptQueue {
    /// The queued prompts of a stored transcript, in order: its pending user items that were
    /// not dropped by a close.
    pub(super) fn from_items(items: &[SessionItem]) -> Self {
        let queued = (0..items.len()).filter_map(|index| queued(items, index));

        Self(queued.collect())
    }

    pub(super) fn push(&mut self, queued: Queued) {
        self.0.push_back(queued);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// The next queued prompt whose item is still waiting (a steer the agent took is not).
    fn next(&mut self, items: &[SessionItem]) -> Option<Queued> {
        while let Some(entry) = self.0.pop_front() {
            if queued(items, entry.index).is_some() {
                return Some(entry);
            }
        }

        None
    }
}

/// The item at `index` as a queued prompt, when it is one: pending and not dropped.
pub(super) fn queued(items: &[SessionItem], index: usize) -> Option<Queued> {
    match items.get(index)? {
        SessionItem::User {
            text,
            pending: true,
            dropped: false,
            ..
        } => Some(Queued {
            text: text.clone(),
            index,
        }),
        _ => None,
    }
}

impl Actor {
    /// Lists `text` as a pending user item and saves it, so a restart keeps it; returns its
    /// index.
    async fn pending_item(&mut self, app: &SharedState, text: String) -> usize {
        let changes = self.transcript.push_user(text, now_ms(), true);
        let index = self.transcript.items.len().saturating_sub(1);

        self.changed(&changes);
        self.save(app, false).await;

        index
    }

    /// Queues `text` behind the running turn (or the agent coming up).
    pub(super) async fn enqueue(&mut self, app: &SharedState, text: String) {
        let index = self.pending_item(app, text.clone()).await;

        self.queue.push(Queued { text, index });
    }

    /// Sends the next queued prompt when the agent is up and no turn runs.
    pub(super) async fn pump(&mut self, app: &SharedState) {
        let ready = matches!(self.link, Link::Up(_))
            && self.turn.is_none()
            && self.closing.is_none()
            && self.sleep_until.is_none();

        if !ready {
            return;
        }

        let Some(queued) = self.queue.next(&self.transcript.items) else {
            return;
        };

        // Stamped with the delivery time: what counts is when the agent got it.
        let changes = self.transcript.deliver(queued.index, now_ms());

        self.changed(&changes);
        self.start_turn(app, queued.text).await;
    }

    /// `session.steer`: joins the running turn through `_dune/steer`; without a running turn it
    /// is a prompt (sent now, or queued).
    pub(super) async fn on_steer(&mut self, app: &SharedState, text: String, reply: Answer) {
        if self.closing.is_some() {
            let _ = reply.send(Err(busy(CLOSING)));

            return;
        }

        let steerable =
            self.turn.is_some() && matches!(self.link, Link::Up(_)) && self.sleep_until.is_none();

        if !steerable {
            return self.on_prompt(app, Some(text), reply).await;
        }

        let index = self.pending_item(app, text.clone()).await;

        if let Some(turn) = self.turn.as_mut() {
            turn.steers.push(index);
        }

        if let Link::Up(up) = &self.link {
            let message_index = u64::try_from(index).unwrap_or(u64::MAX);
            let answer = up
                .client
                .steer(&up.acp_id, &[text_block(&text)], message_index);

            let inner = self.inner.clone();

            tokio::spawn(async move {
                let result = answer.await.unwrap_or(Err(AcpError::Exited));
                let _ = inner.send(Inner::Steered {
                    index,
                    text,
                    result,
                });
            });
        }

        let _ = reply.send(Ok(self.session_reply()));
    }

    /// The agent's answer to a steer: a refusal (or a lost connection) queues the text.
    pub(super) async fn on_steered(
        &mut self,
        app: &SharedState,
        index: usize,
        text: String,
        result: Result<Value, AcpError>,
    ) {
        let Err(error) = result else {
            return;
        };

        tracing::debug!(%error, session = %self.row.id, "the steer joins the queue");
        self.queue.push(Queued { text, index });
        self.pump(app).await;
    }
}

/// The `session/cancel` answer for a permission request that a stop leaves unanswered.
pub(super) fn cancelled_outcome() -> Value {
    json!({"outcome": {"outcome": "cancelled"}})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(text: &str, pending: bool) -> SessionItem {
        SessionItem::User {
            text: text.to_owned(),
            at: 1,
            pending,
            dropped: false,
        }
    }

    #[test]
    fn the_queue_is_rebuilt_from_pending_items_and_skips_taken_ones() {
        let mut items = vec![user("a", false), user("b", true), user("c", true)];
        let mut queue = PromptQueue::from_items(&items);

        assert!(!queue.is_empty());

        // The agent took "b" as a steer meanwhile.
        items[1] = user("b", false);

        assert_eq!(
            queue.next(&items),
            Some(Queued {
                text: "c".to_owned(),
                index: 2
            })
        );
        assert_eq!(queue.next(&items), None);
    }

    #[test]
    fn dropped_prompts_are_never_queued() {
        let items = vec![
            SessionItem::User {
                text: "gone".to_owned(),
                at: 1,
                pending: true,
                dropped: true,
            },
            user("kept", true),
        ];
        let mut queue = PromptQueue::from_items(&items);

        assert_eq!(queue.next(&items).map(|queued| queued.index), Some(1));
        assert_eq!(queue.next(&items), None);
    }
}
