// Adapted from moe (crates/moe-core/src/sleep.rs), AGPL-3.0-only.

//! Quota rules: when an agent hits its plan limit its sessions sleep until the quota resets.
//! Pure logic with no I/O: the reset parser, the plan-limit tests, the sleep decision for a
//! finished turn and the wake action.

mod reset;

use serde_json::Value;

pub use reset::parse_reset;

/// `secs` (unix seconds) as an RFC 3339 UTC time (`2026-12-26T10:00:00Z`); the epoch for a
/// value out of range.
pub fn rfc3339_utc(secs: i64) -> String {
    jiff::Timestamp::from_second(secs)
        .unwrap_or_default()
        .to_string()
}

/// Seconds after the reset before sessions wake (the quota rarely resets to the second).
pub const WAKE_GRACE_SECS: i64 = 60;
/// Used when neither the limits nor the error text says when the quota resets.
pub const FALLBACK_SLEEP_SECS: i64 = 1800;
/// The prompt sent to a session whose turn the limit cut.
pub const CONTINUE_PROMPT: &str = "continue";

/// The reset the error text names wins (it is the window that just failed), then the limits'
/// blocking window, then a blind guess. Only values after `now` count.
pub fn choose_until(exact: Option<i64>, parsed: Option<i64>, now: i64) -> i64 {
    [parsed, exact]
        .into_iter()
        .flatten()
        .find(|t| *t > now)
        .unwrap_or(now.saturating_add(FALLBACK_SLEEP_SECS))
}

/// A real plan limit ("You've hit your 5-hour limit · resets 1pm"), not a transient 429/529.
pub fn is_plan_limit(text: &str) -> bool {
    let t = text.to_ascii_lowercase();

    (!is_context_limit(text) && t.contains("hit your") && t.contains("limit"))
        || t.contains("usage limit")
        || t.contains("limit reached")
}

/// The request did not fit the model's context window: not a plan limit, so no sleep.
pub fn is_context_limit(text: &str) -> bool {
    let t = text.to_ascii_lowercase();

    [
        "prompt is too long",
        "context window",
        "context length",
        "maximum context",
        "too many tokens",
    ]
    .iter()
    .any(|k| t.contains(k))
}

/// A Codex plan denial, including the normalized text the adapter sends.
pub fn is_codex_plan_limit(text: &str) -> bool {
    let t = text.to_ascii_lowercase();

    t.contains("hit your usage limit")
        || t.contains("usage limit reached")
        || t.starts_with("codex usage limit:")
}

fn is_rejected(limits: Option<&Value>) -> bool {
    limits.and_then(|l| l.get("status")).and_then(Value::as_str) == Some("rejected")
}

/// A Claude turn error sleeps on a plan limit, or on a 429 right after a rejected limit.
fn claude_sleep(error: &Value, limits: Option<&Value>, now: i64) -> Option<i64> {
    let message = error.get("message").and_then(Value::as_str).unwrap_or("");

    if is_context_limit(message) {
        return None;
    }

    let rejected = is_rejected(limits);
    let status_429 = error.get("status").and_then(Value::as_i64) == Some(429);

    if !(is_plan_limit(message) || (status_429 && rejected)) {
        return None;
    }

    let exact = limits
        .filter(|_| rejected)
        .and_then(|l| l.get("resetsAt"))
        .and_then(Value::as_i64);

    Some(choose_until(exact, parse_reset(message, now, None), now))
}

/// The latest reset of a Codex window (`primary` or `secondary`) that is used up.
fn exhausted_reset(limits: Option<&Value>) -> Option<i64> {
    let limits = limits?;

    ["primary", "secondary"]
        .into_iter()
        .filter_map(|k| limits.get(k))
        .filter(|w| w.get("usedPercent").and_then(Value::as_f64) >= Some(100.0))
        .filter_map(|w| w.get("resetsAt").and_then(Value::as_i64))
        .max()
}

/// A Codex quota error always sleeps.
fn codex_sleep(error: &Value, limits: Option<&Value>, now: i64) -> i64 {
    let message = error.get("message").and_then(Value::as_str).unwrap_or("");
    let reported = error
        .get("reportedAt")
        .and_then(Value::as_i64)
        .unwrap_or(now);

    exhausted_reset(limits)
        .or_else(|| parse_reset(message, reported.min(now), None))
        .unwrap_or(reported.saturating_add(FALLBACK_SLEEP_SECS))
}

/// Reads the prompt response of a finished turn and says until when its account sleeps.
/// The rules come from the `_meta.dune` block, not from the profile's engine. A turn error
/// tagged `source: "codex"` never sleeps: Codex quota failures arrive as `quotaError`.
pub fn turn_sleep(result: &Value, limits: Option<&Value>, now: i64) -> Option<i64> {
    let meta = result.get("_meta")?.get("dune")?;

    if let Some(quota) = meta.get("quotaError") {
        return Some(codex_sleep(quota, limits, now));
    }

    let error = meta.get("turnError")?;

    if !matches!(
        error.get("source").and_then(Value::as_str),
        None | Some("claude")
    ) {
        return None;
    }

    claude_sleep(error, limits, now)
}

/// What a session does when its account wakes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wake {
    /// Send its queued prompts, in order.
    Queued,
    /// Its turn was cut by the limit: tell it to continue.
    Continue,
    /// Nothing to resume: it just leaves the sleeping state.
    Idle,
}

/// Queued prompts first, then a cut turn continues, else idle.
pub fn wake_action(queued: usize, cut: bool) -> Wake {
    if queued > 0 {
        Wake::Queued
    } else if cut {
        Wake::Continue
    } else {
        Wake::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::rfc3339_utc;

    #[test]
    fn a_reset_prints_as_rfc_3339_utc() {
        assert_eq!(rfc3339_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_utc(1_798_279_200), "2026-12-26T10:00:00Z");
    }
}
