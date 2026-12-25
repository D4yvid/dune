// Adapted from moe (crates/moe-core/src/transcript/apply.rs), AGPL-3.0-only.

use dune_proto::model::transcript::{PlanStatus, PlanStep, SessionItem};
use serde_json::Value;

use super::{Changes, Transcript};

/// Text of a content block; non-text blocks have none.
pub(super) fn block_text(block: &Value) -> Option<String> {
    match block["type"].as_str()? {
        "text" => block["text"].as_str().map(str::to_string),
        "resource_link" => {
            let name = block["name"].as_str().unwrap_or("link");

            Some(format!(
                "[{name}]({})",
                block["uri"].as_str().unwrap_or_default()
            ))
        }
        "resource" => block["resource"]["text"]
            .as_str()
            .map(|t| format!("\n```\n{t}\n```\n")),
        _ => None,
    }
}

impl Transcript {
    /// Folds one `session/update` params object (`{sessionId, update}`).
    pub fn apply(&mut self, params: &Value) -> Changes {
        let u = &params["update"];

        match u["sessionUpdate"].as_str().unwrap_or_default() {
            "agent_message_chunk" => self.agent_chunk(u, false),
            "agent_thought_chunk" => self.agent_chunk(u, true),
            "user_message_chunk" => self.user_chunk(u),
            "tool_call" => self.tool_call(u),
            "tool_call_update" => self.tool_call_update(u),
            "plan" => self.plan(u),
            "compaction" => self.compaction(u),
            "error" => self.error(u),
            "session_info_update" => self.session_info(u),
            "_dune_steer_taken" => u["messageIndex"]
                .as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .map_or_else(Vec::new, |i| self.steer_taken(i)),
            _ => Vec::new(),
        }
    }

    /// Index of the open Agent/Thought item of the running turn: the last item,
    /// looking past queued (pending) user messages.
    fn open_chunk_target(&self, thought: bool) -> Option<usize> {
        let index = self
            .items
            .iter()
            .rposition(|i| !matches!(i, SessionItem::User { pending: true, .. }))?;
        let fits = matches!(
            (&self.items[index], thought),
            (SessionItem::Thought { .. }, true) | (SessionItem::Agent { .. }, false)
        );

        fits.then_some(index)
    }

    // A chunk after a TurnEnd starts a new item (per the task brief).
    // moe's card #574 folds it into the answer before the TurnEnd instead.
    fn agent_chunk(&mut self, u: &Value, thought: bool) -> Changes {
        let Some(text) = block_text(&u["content"]).filter(|t| !t.is_empty()) else {
            return Vec::new();
        };

        match self.open_chunk_target(thought) {
            Some(index) => {
                if let SessionItem::Agent { text: t } | SessionItem::Thought { text: t } =
                    &mut self.items[index]
                {
                    t.push_str(&text);
                }

                vec![index]
            }
            None if thought => self.push(SessionItem::Thought { text }),
            None => self.push(SessionItem::Agent { text }),
        }
    }

    /// A user chunk echoes the prompt that was sent: it joins the last
    /// non-pending item when that is a User, else starts a new User.
    fn user_chunk(&mut self, u: &Value) -> Changes {
        let text = block_text(&u["content"]).unwrap_or_default();
        let last = self
            .items
            .iter()
            .rposition(|i| !matches!(i, SessionItem::User { pending: true, .. }));

        if let Some(index) = last
            && let SessionItem::User { text: t, .. } = &mut self.items[index]
        {
            t.push_str(&text);

            return vec![index];
        }

        self.push(SessionItem::User {
            text,
            at: 0,
            pending: false,
            dropped: false,
        })
    }

    fn plan(&mut self, u: &Value) -> Changes {
        let steps: Vec<PlanStep> = u["entries"]
            .as_array()
            .map_or_else(Vec::new, |entries| entries.iter().map(plan_step).collect());
        let turn_start = self
            .items
            .iter()
            .rposition(|i| {
                matches!(
                    i,
                    SessionItem::User { pending: false, .. } | SessionItem::TurnEnd { .. }
                )
            })
            .map_or(0, |i| i + 1);
        let existing = self
            .items
            .iter()
            .enumerate()
            .skip(turn_start)
            .rev()
            .find(|(_, i)| matches!(i, SessionItem::Plan { .. }))
            .map(|(index, _)| index);

        match existing {
            Some(index) => {
                self.items[index] = SessionItem::Plan { steps };

                vec![index]
            }
            None => self.push(SessionItem::Plan { steps }),
        }
    }

    fn compaction(&mut self, u: &Value) -> Changes {
        let done = u["status"] == "completed";
        let open = self
            .items
            .iter()
            .rposition(|i| matches!(i, SessionItem::Compaction { done: false }));

        match open {
            Some(index) if done => {
                self.items[index] = SessionItem::Compaction { done: true };

                vec![index]
            }
            Some(_) => Vec::new(),
            None => self.push(SessionItem::Compaction { done }),
        }
    }

    fn error(&mut self, u: &Value) -> Changes {
        let text = u["message"]
            .as_str()
            .or_else(|| u["text"].as_str())
            .unwrap_or_default()
            .trim()
            .to_string();

        if text.is_empty() {
            return Vec::new();
        }

        // Claude Code often emits the error as an agent text block right
        // before the error itself; that echo becomes the error item.
        let echo = matches!(self.items.last(), Some(SessionItem::Agent { text: prev }) if prev.trim().is_empty() || prev.trim() == text);
        let before = self.items.len() - usize::from(echo);

        // A repeat of the error before the echo changes nothing, and the echo stays. moe drops
        // the echo here; this transcript never shrinks, so every change can be reported.
        if before > 0
            && matches!(&self.items[before - 1], SessionItem::Error { text: prev } if prev.trim() == text)
        {
            return Vec::new();
        }

        if echo {
            self.items[before] = SessionItem::Error { text };

            return vec![before];
        }

        self.push(SessionItem::Error { text })
    }

    fn session_info(&mut self, u: &Value) -> Changes {
        if let Some(title) = u["title"].as_str() {
            self.title = Some(title.to_string());
        }
        if let Some(token) = u["_meta"]["dune"]["resume"].as_str() {
            self.resume_token = Some(token.to_string());
        }

        Vec::new()
    }
}

fn plan_step(entry: &Value) -> PlanStep {
    let status = match entry["status"].as_str() {
        Some("completed") => PlanStatus::Done,
        Some("in_progress") => PlanStatus::Running,
        _ => PlanStatus::Pending,
    };

    PlanStep {
        content: entry["content"].as_str().unwrap_or_default().to_string(),
        status,
    }
}
