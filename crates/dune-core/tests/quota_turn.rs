// Adapted from moe (crates/moe-core/src/sleep.rs), AGPL-3.0-only.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_core::quota::{FALLBACK_SLEEP_SECS, Wake, parse_reset, turn_sleep, wake_action};
use serde_json::json;

fn ts(s: &str) -> i64 {
    s.parse::<jiff::Timestamp>().unwrap().as_second()
}

// 2026-12-02 15:00 UTC.
const NOW: &str = "2026-12-02T15:00:00Z";

fn claude_error(message: &str, status: Option<u16>) -> serde_json::Value {
    let mut err = json!({ "message": message });
    if let Some(s) = status {
        err["status"] = json!(s);
    }

    json!({ "stopReason": "end_turn", "_meta": { "dune": { "turnError": err } } })
}

#[test]
fn a_claude_turn_error_with_a_plan_limit_sleeps_until_the_named_reset() {
    let now = ts(NOW);
    let r = claude_error(
        "You've hit your 5-hour limit · resets 1pm (America/Sao_Paulo)",
        None,
    );
    assert_eq!(turn_sleep(&r, None, now), Some(ts("2026-12-02T16:00:00Z")));
    let bare = claude_error("You've hit your limit", None);
    assert_eq!(
        turn_sleep(&bare, None, now),
        Some(now + FALLBACK_SLEEP_SECS)
    );
    let limits = json!({ "status": "rejected", "resetsAt": now + 99 });
    assert_eq!(turn_sleep(&bare, Some(&limits), now), Some(now + 99));
    // The reset named in the text wins over the limits API.
    let limits = json!({ "status": "rejected", "resetsAt": now + 5 });
    assert_eq!(
        turn_sleep(&r, Some(&limits), now),
        Some(ts("2026-12-02T16:00:00Z"))
    );
    let explicit = json!({ "stopReason": "end_turn", "_meta": { "dune": { "turnError": {
        "source": "claude", "message": "You've hit your limit", "code": "x" } } } });
    assert_eq!(
        turn_sleep(&explicit, None, now),
        Some(now + FALLBACK_SLEEP_SECS)
    );
}

#[test]
fn a_claude_429_sleeps_only_when_the_last_limit_was_rejected() {
    let now = ts(NOW);
    let r = claude_error("429 Too Many Requests", Some(429));
    assert_eq!(turn_sleep(&r, None, now), None);
    assert_eq!(
        turn_sleep(&r, Some(&json!({ "status": "allowed" })), now),
        None
    );
    let rejected = json!({ "status": "rejected", "resetsAt": now + 600 });
    assert_eq!(turn_sleep(&r, Some(&rejected), now), Some(now + 600));
    let no_reset = json!({ "status": "rejected" });
    assert_eq!(
        turn_sleep(&r, Some(&no_reset), now),
        Some(now + FALLBACK_SLEEP_SECS)
    );
    let ctx = claude_error("Prompt is too long (429 tokens)", Some(429));
    assert_eq!(turn_sleep(&ctx, Some(&rejected), now), None);
}

#[test]
fn an_overloaded_529_never_sleeps() {
    let now = ts(NOW);
    let r = claude_error("API Error: 529 overloaded_error", Some(529));
    assert_eq!(turn_sleep(&r, None, now), None);
    let rejected = json!({ "status": "rejected", "resetsAt": now + 600 });
    assert_eq!(turn_sleep(&r, Some(&rejected), now), None);
}

fn codex_quota(message: &str, reported_at: i64) -> serde_json::Value {
    json!({ "_meta": { "dune": { "quotaError": { "message": message, "reportedAt": reported_at } } } })
}

#[test]
fn a_codex_quota_error_uses_the_exhausted_window_reset() {
    let now = ts(NOW);
    let limits = json!({
        "primary": { "usedPercent": 100, "resetsAt": now + 100 },
        "secondary": { "usedPercent": 100, "resetsAt": now + 900 },
    });
    let r = codex_quota("You've hit your usage limit", now);
    assert_eq!(turn_sleep(&r, Some(&limits), now), Some(now + 900));
    let partial = json!({
        "primary": { "usedPercent": 40, "resetsAt": now + 100 },
        "secondary": { "usedPercent": 100.0, "resetsAt": now + 700 },
    });
    assert_eq!(turn_sleep(&r, Some(&partial), now), Some(now + 700));
    assert_eq!(turn_sleep(&r, None, now), Some(now + FALLBACK_SLEEP_SECS));
}

#[test]
fn a_replayed_codex_error_resolves_against_its_report_time() {
    let reported = ts("2026-12-02T19:08:53Z");
    let later = ts("2026-12-02T22:10:00Z");
    let msg = "You’ve hit your usage limit. Try again at 7:08 PM.";
    let r = codex_quota(msg, reported);
    // 19:08 UTC reported, UTC clock "7:08 PM" is the day's 19:08: already passed, so tomorrow.
    let got = turn_sleep(&r, None, later);
    assert_eq!(got, parse_reset(msg, reported, None));
    let plain = codex_quota("Usage limit reached", reported);
    assert_eq!(
        turn_sleep(&plain, None, later),
        Some(reported + FALLBACK_SLEEP_SECS)
    );
}

#[test]
fn a_result_without_dune_meta_never_sleeps() {
    let now = ts(NOW);
    assert_eq!(
        turn_sleep(&json!({ "stopReason": "end_turn" }), None, now),
        None
    );
    assert_eq!(
        turn_sleep(&json!({ "_meta": { "other": {} } }), None, now),
        None
    );
    assert_eq!(turn_sleep(&json!(null), None, now), None);
}

#[test]
fn a_codex_turn_error_never_sleeps_even_with_a_plan_limit_message() {
    let now = ts(NOW);
    let r = json!({ "_meta": { "dune": { "turnError": {
        "source": "codex", "message": "You've hit your usage limit", "code": "x" } } } });
    let rejected = json!({ "status": "rejected", "resetsAt": now + 600 });
    assert_eq!(turn_sleep(&r, None, now), None);
    assert_eq!(turn_sleep(&r, Some(&rejected), now), None);
}

#[test]
fn wake_sends_the_queue_then_continues_a_cut_turn() {
    assert_eq!(wake_action(2, true), Wake::Queued);
    assert_eq!(wake_action(1, false), Wake::Queued);
    assert_eq!(wake_action(0, true), Wake::Continue);
    assert_eq!(wake_action(0, false), Wake::Idle);
}

#[test]
fn an_unknown_source_never_sleeps() {
    let now = ts(NOW);
    let r = json!({ "_meta": { "dune": { "turnError": {
        "source": "antigravity", "message": "You've hit your usage limit" } } } });
    assert_eq!(turn_sleep(&r, None, now), None);
}

#[test]
fn engine_supplied_extremes_do_not_overflow() {
    let r = json!({ "_meta": { "dune": { "quotaError": {
        "message": "Usage limit reached", "reportedAt": i64::MAX } } } });
    assert_eq!(turn_sleep(&r, None, 1_000), Some(i64::MAX));
    let claude = json!({ "_meta": { "dune": { "turnError": {
        "message": "You've hit your limit" } } } });
    assert_eq!(turn_sleep(&claude, None, i64::MAX - 10), Some(i64::MAX));
}
