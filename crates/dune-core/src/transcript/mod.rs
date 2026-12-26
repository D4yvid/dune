//! The transcript fold: ACP `session/update` params become typed items.

mod apply;
mod permission;
mod tools;

use dune_proto::model::channel::ToolStatus;
use dune_proto::model::transcript::SessionItem;
use serde_json::Value;

/// The indices of the items an operation touched, in order.
pub type Changes = Vec<usize>;

/// A session transcript: its items plus the metadata agents report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Transcript {
    pub items: Vec<SessionItem>,
    pub resume_token: Option<String>,
    pub title: Option<String>,
}

impl Transcript {
    /// Adds a user message; `pending` marks one queued behind a running turn.
    pub fn push_user(&mut self, text: String, at: u64, pending: bool) -> Changes {
        self.push(SessionItem::User {
            text,
            at,
            pending,
            dropped: false,
        })
    }

    /// Marks every queued prompt as dropped (its session closed before sending it); returns
    /// their indices.
    pub fn drop_pending(&mut self) -> Changes {
        let mut changes = Changes::new();

        for (index, item) in self.items.iter_mut().enumerate() {
            if let SessionItem::User {
                pending: true,
                dropped: dropped @ false,
                ..
            } = item
            {
                *dropped = true;
                changes.push(index);
            }
        }

        changes
    }

    /// Sends the queued prompt at `index`: no longer pending, and stamped with the delivery time
    /// `at`.
    pub fn deliver(&mut self, index: usize, at: u64) -> Changes {
        match self.items.get_mut(index) {
            Some(SessionItem::User {
                pending: pending @ true,
                at: stamped,
                ..
            }) => {
                *pending = false;
                *stamped = at;

                vec![index]
            }
            _ => Vec::new(),
        }
    }

    /// Marks the queued user message at `message_index` as delivered.
    pub fn steer_taken(&mut self, message_index: usize) -> Changes {
        match self.items.get_mut(message_index) {
            Some(SessionItem::User {
                pending: pending @ true,
                ..
            }) => {
                *pending = false;

                vec![message_index]
            }
            _ => Vec::new(),
        }
    }

    /// Adds an error item.
    pub fn push_error(&mut self, text: String) -> Changes {
        self.push(SessionItem::Error { text })
    }

    /// Adds a notice item: something the owner should know that is not an error.
    pub fn push_notice(&mut self, text: String) -> Changes {
        self.push(SessionItem::Notice { text })
    }

    /// Closes the turn with the `session/prompt` response: running tools of
    /// this turn are settled, then a `TurnEnd` is pushed.
    pub fn end_turn(&mut self, result: &Value, secs: u32) -> Changes {
        let cancelled = result["stopReason"].as_str() == Some("cancelled");
        let settled = if cancelled {
            ToolStatus::Failed
        } else {
            ToolStatus::Done
        };
        let from = self
            .items
            .iter()
            .rposition(|i| matches!(i, SessionItem::TurnEnd { .. }))
            .map_or(0, |i| i + 1);
        let mut changes = Changes::new();
        for (index, item) in self.items.iter_mut().enumerate().skip(from) {
            if let SessionItem::Tool {
                status: status @ ToolStatus::Running,
                ..
            } = item
            {
                *status = settled;
                changes.push(index);
            }
        }
        changes.extend(
            self.push(SessionItem::TurnEnd {
                stop_reason: result["stopReason"]
                    .as_str()
                    .unwrap_or("end_turn")
                    .to_string(),
                secs,
            }),
        );

        changes
    }

    pub(crate) fn push(&mut self, item: SessionItem) -> Changes {
        self.items.push(item);

        vec![self.items.len() - 1]
    }
}
