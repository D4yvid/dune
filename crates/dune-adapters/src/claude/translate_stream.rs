// Adapted from moe (crates/moe-adapters/src/claude.rs), AGPL-3.0-only.
//! The answer as it streams (`stream_event` deltas) and as it lands (`assistant` messages).

use serde_json::{Value, json};

use super::tools::{plan, tool_call};
use super::translate::Translate;

/// Tokens a request put in the context window.
pub(super) fn context_tokens(usage: &Value) -> u64 {
    [
        "input_tokens",
        "cache_read_input_tokens",
        "cache_creation_input_tokens",
    ]
    .iter()
    .filter_map(|key| usage[key].as_u64())
    .sum()
}

fn chunk(kind: &str, text: &Value) -> Value {
    json!({"sessionUpdate": kind, "content": {"type": "text", "text": text}})
}

impl Translate {
    fn record_usage(&mut self, usage: &Value) {
        let tokens = context_tokens(usage);

        if tokens > 0 {
            self.last_context = tokens;
        }
    }

    pub(super) fn stream_event(&mut self, event: &Value) {
        let delta = &event["delta"];

        match (event["type"].as_str(), delta["type"].as_str()) {
            (Some("message_start"), _) => {
                self.streamed_text = false;
                self.streamed_thinking = false;
                self.record_usage(&event["message"]["usage"]);
            }
            (Some("content_block_delta"), Some("text_delta")) if non_empty(&delta["text"]) => {
                self.streamed_text = true;
                self.up(chunk("agent_message_chunk", &delta["text"]));
            }
            (Some("content_block_delta"), Some("thinking_delta"))
                if non_empty(&delta["thinking"]) =>
            {
                self.streamed_thinking = true;
                self.up(chunk("agent_thought_chunk", &delta["thinking"]));
            }
            _ => {}
        }
    }

    /// The whole message: text and thinking only when they did not stream, and the tool calls.
    pub(super) fn assistant(&mut self, message: &Value) {
        self.record_usage(&message["message"]["usage"]);

        for block in message["message"]["content"]
            .as_array()
            .into_iter()
            .flatten()
        {
            match block["type"].as_str() {
                Some("text") if !self.streamed_text => {
                    self.up(chunk("agent_message_chunk", &block["text"]));
                }
                Some("thinking") if !self.streamed_thinking && non_blank(&block["thinking"]) => {
                    self.up(chunk("agent_thought_chunk", &block["thinking"]));
                }
                Some("tool_use") if block["name"] == "TodoWrite" => self.up(plan(&block["input"])),
                Some("tool_use") => self.up(tool_call(message, block)),
                _ => {}
            }
        }
    }
}

fn non_empty(text: &Value) -> bool {
    text.as_str().is_some_and(|text| !text.is_empty())
}

fn non_blank(text: &Value) -> bool {
    text.as_str().is_some_and(|text| !text.trim().is_empty())
}
