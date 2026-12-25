// Adapted from moe (crates/moe-adapters/src/codex.rs), AGPL-3.0-only.
//! Codex usage-limit errors, as the `_meta.dune` blocks the daemon's quota clock reads.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

fn quota_message(message: &str) -> bool {
    let message = message.to_ascii_lowercase();

    message.contains("hit your usage limit")
        || message.contains("usage limit reached")
        || message.starts_with("codex usage limit:")
}

/// The text of `error` when it is a usage-limit error. A rate limit is not one.
pub(super) fn codex_quota_error(error: &Value) -> Option<String> {
    let message = error["message"].as_str().unwrap_or_default();
    let info = error["codexErrorInfo"]
        .as_str()
        .or_else(|| error["data"]["codexErrorInfo"].as_str());

    if quota_message(message) && info.is_none_or(|kind| kind == "usageLimitExceeded") {
        return Some(message.to_owned());
    }

    if info == Some("usageLimitExceeded") {
        return Some(if message.is_empty() {
            "Codex usage limit reached".to_owned()
        } else {
            format!("Codex usage limit: {message}")
        });
    }

    None
}

/// `{"message", "reportedAt"}`; `reported_at` defaults to now (Unix seconds).
pub(super) fn quota_metadata(message: String, reported_at: Option<i64>) -> Value {
    let reported_at = reported_at.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|elapsed| i64::try_from(elapsed.as_secs()).ok())
            .unwrap_or(0)
    });

    json!({"message": message, "reportedAt": reported_at})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_usage_limit_is_a_quota_error() {
        let message = "You’ve hit your usage limit. Try again at 7:08 PM.";
        let error = json!({"codexErrorInfo": "usageLimitExceeded", "message": message});

        assert_eq!(codex_quota_error(&error).as_deref(), Some(message));
        assert_eq!(
            codex_quota_error(
                &json!({"codexErrorInfo": "usageLimitExceeded", "message": "Plan exhausted"})
            )
            .as_deref(),
            Some("Codex usage limit: Plan exhausted")
        );
        assert_eq!(
            codex_quota_error(&json!({"data": {"codexErrorInfo": "usageLimitExceeded"}}))
                .as_deref(),
            Some("Codex usage limit reached")
        );
        assert!(
            codex_quota_error(
                &json!({"message": "API is overloaded", "codexErrorInfo": "rateLimitExceeded"})
            )
            .is_none()
        );
        assert!(
            codex_quota_error(&json!({"message": message, "codexErrorInfo": "rateLimitExceeded"}))
                .is_none()
        );
    }

    #[test]
    fn the_metadata_stamps_now_by_default() {
        assert_eq!(
            quota_metadata("m".to_owned(), Some(5)),
            json!({"message": "m", "reportedAt": 5})
        );
        assert!(
            quota_metadata("m".to_owned(), None)["reportedAt"]
                .as_i64()
                .is_some_and(|t| t > 0)
        );
    }
}
