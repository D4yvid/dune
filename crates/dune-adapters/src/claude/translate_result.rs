// Adapted from moe (crates/moe-adapters/src/claude.rs), AGPL-3.0-only.
//! The `result` that ends a Claude turn: the context usage, an error, and the prompt response.

use std::sync::Arc;

use serde_json::{Value, json};

use super::Claude;
use super::translate::Translate;
use super::translate_stream::context_tokens;
use crate::{Done, locked};

/// What fills a context window when the CLI names none.
const DEFAULT_WINDOW: u64 = 200_000;

fn stop_reason(cancelled: bool, message: &Value) -> &'static str {
    if cancelled {
        return "cancelled";
    }

    match message["subtype"].as_str() {
        Some("error_max_turns") => "max_turn_requests",
        _ => "end_turn",
    }
}

/// The prompt response for `message`.
fn response(stop: &str, message: &Value) -> Value {
    let usage = &message["usage"];
    let input = usage["input_tokens"].as_u64().unwrap_or(0);
    let output = usage["output_tokens"].as_u64().unwrap_or(0);

    json!({
        "stopReason": stop,
        "usage": {"inputTokens": input, "outputTokens": output, "totalTokens": input + output},
    })
}

/// `_meta.dune.turnError` for a failed `result`: its text, the HTTP status when the CLI gave
/// one, and whether the stream ended with no stop reason and no text.
fn turn_error(message: &Value) -> Value {
    let text = message["result"].as_str();
    let blank = text.is_none_or(|text| text.trim().is_empty());

    json!({
        "source": "claude",
        "message": text.unwrap_or_default(),
        "status": message["api_error_status"],
        "noStopReason": message["stop_reason"].is_null() && blank,
    })
}

/// Ends the turn `message` closes, under the `turn` lock: the prompt's `Done` and response when
/// it answers the prompt, and whether it is an error to show.
fn close_turn(me: &Claude, message: &Value) -> (Option<(Done, Value)>, bool) {
    let mut turn = locked(&me.turn);
    let stop = stop_reason(turn.cancelled, message);
    let failed = message["is_error"] == true && stop == "end_turn";

    // A result before the prompt's echo ends a turn Claude started on its own, and answers
    // nobody. One while a steer is pending is held until the steer's own turn ends.
    let mut result = response(stop, message);

    if failed {
        result["_meta"] = json!({"dune": {"turnError": turn_error(message)}});
    }

    let answers = turn.record(result);
    let pending_steers = turn.steers.len();

    tracing::info!(subtype = %message["subtype"], stop, answers, pending_steers, "claude turn ended");

    (turn.take_finish(), failed)
}

impl Translate {
    pub(super) fn result(&mut self, me: &Arc<Claude>, message: &Value) {
        self.usage(message);

        let (finished, error) = close_turn(me, message);

        if error {
            let text = message["result"].as_str().unwrap_or("Claude Code failed");

            self.up(json!({"sessionUpdate": "error", "message": text}));
        }

        // `done` runs after the guard drops: it may re-enter the adapter.
        if let Some((done, result)) = finished {
            done(Ok(result));
        }
    }

    /// `usage_update`: `result.usage` sums every API call of the turn, so the last single
    /// request's usage is used when there is one.
    fn usage(&self, message: &Value) {
        let used = if self.last_context > 0 {
            self.last_context
        } else {
            context_tokens(&message["usage"])
        };

        let size = message["modelUsage"]
            .as_object()
            .and_then(|models| {
                models
                    .values()
                    .find_map(|model| model["contextWindow"].as_u64())
            })
            .unwrap_or(DEFAULT_WINDOW);

        let mut update = json!({"sessionUpdate": "usage_update", "used": used, "size": size});

        if let Some(cost) = message["total_cost_usd"].as_f64() {
            update["cost"] = json!({"amount": cost, "currency": "USD"});
        }

        self.up(update);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stop_reason_follows_cancel_and_max_turns() {
        let max = json!({"subtype": "error_max_turns"});

        assert_eq!(stop_reason(true, &max), "cancelled");
        assert_eq!(stop_reason(false, &max), "max_turn_requests");
        assert_eq!(
            stop_reason(false, &json!({"subtype": "success"})),
            "end_turn"
        );
        assert_eq!(
            response(
                "end_turn",
                &json!({"usage": {"input_tokens": 2, "output_tokens": 3}})
            )["usage"],
            json!({"inputTokens": 2, "outputTokens": 3, "totalTokens": 5})
        );
    }

    #[test]
    fn an_error_result_becomes_a_turn_error() {
        let blank = json!({"is_error": true, "result": " ", "stop_reason": null});
        let overloaded = json!({"result": "API Error: 529", "api_error_status": 529});

        assert_eq!(
            turn_error(&overloaded),
            json!({"source": "claude", "message": "API Error: 529", "status": 529, "noStopReason": false})
        );
        assert_eq!(turn_error(&blank)["noStopReason"], true);
        assert_eq!(
            turn_error(&json!({"result": "", "stop_reason": "end_turn"}))["noStopReason"],
            false
        );
    }
}
