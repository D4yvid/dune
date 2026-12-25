//! Usage-limit and turn-error metadata on Codex turn results, and what the daemon's quota clock
//! makes of it. The `rateLimitExceeded`, `completedAt` and `error.data.codexErrorInfo` shapes
//! come from moe and are not yet verified against a recorded real engine.

use dune_core::quota::turn_sleep;
use serde_json::{Value, json};

use crate::bench::{Bench, texts};

const NOW: i64 = 1_796_240_100;

fn turn(fixture: &str) -> (Vec<Value>, Value) {
    let mut bench = Bench::open(&[("turn-start-1", fixture)], &json!({}));

    bench.turn("hi")
}

#[test]
fn a_codex_quota_rejection_at_turn_start_is_replayable() {
    let (_, reply) = turn("quota-start");
    let quota = &reply["result"]["_meta"]["dune"]["quotaError"];

    assert_eq!(reply["result"]["stopReason"], "end_turn");
    assert_eq!(quota["message"], "Codex usage limit: Plan exhausted");
    assert!(quota["reportedAt"].as_i64().is_some_and(|stamp| stamp > 0));
    assert!(reply["error"].is_null());
    assert!(turn_sleep(&reply["result"], None, NOW).is_some());
}

#[test]
fn a_codex_quota_notification_is_reported_on_the_failed_turn() {
    let (updates, reply) = turn("quota-turn");

    assert_eq!(
        reply["result"]["_meta"]["dune"]["quotaError"],
        json!({"message": "You've hit your usage limit. Try again at 7:08 PM.", "reportedAt": 1_796_240_000})
    );
    assert!(reply["result"]["_meta"]["dune"]["turnError"].is_null());
    assert_eq!(reply["result"]["stopReason"], "end_turn");
    assert!(texts(&updates, "agent_message_chunk").is_empty());
    assert!(turn_sleep(&reply["result"], None, NOW).is_some());
}

#[test]
fn a_failed_codex_turn_without_quota_carries_the_turn_error() {
    let (_, reply) = turn("failed");
    let meta = &reply["result"]["_meta"]["dune"];

    assert_eq!(
        meta["turnError"],
        json!({"source": "codex", "message": "stream disconnected before completion", "code": null})
    );
    assert!(meta["quotaError"].is_null());
    assert!(turn_sleep(&reply["result"], None, NOW).is_none());
}

#[test]
fn a_rate_limited_codex_error_is_not_a_quota_error() {
    let (updates, reply) = turn("quota-rate");
    let meta = &reply["result"]["_meta"]["dune"];

    assert!(meta["quotaError"].is_null());
    assert_eq!(meta["turnError"]["code"], "rateLimitExceeded");
    assert_eq!(meta["turnError"]["source"], "codex");
    assert_eq!(
        texts(&updates, "agent_message_chunk"),
        ["\n\n**Error:** API is overloaded"]
    );
    assert!(turn_sleep(&reply["result"], None, NOW).is_none());
}

#[test]
fn a_quota_notice_between_turns_does_not_reach_the_next_turn() {
    let (updates, reply) = turn("quota-stale");
    let meta = &reply["result"]["_meta"]["dune"];

    assert!(meta["quotaError"].is_null());
    assert_eq!(meta["turnError"]["source"], "codex");
    assert!(
        texts(&updates, "agent_message_chunk")
            .iter()
            .any(|text| text.contains("hit your usage limit"))
    );
}

#[test]
fn a_held_quota_on_a_turn_that_did_not_fail_is_shown() {
    let (updates, reply) = turn("quota-unused");

    assert!(reply["result"]["_meta"].is_null());
    assert!(
        texts(&updates, "agent_message_chunk")
            .iter()
            .any(|text| text.contains("**Codex:** You've hit your usage limit"))
    );
}

#[test]
fn a_held_quota_is_shown_when_codex_exits_before_the_turn_completes() {
    let (updates, reply) = turn("quota-exit");

    assert_eq!(reply["error"]["message"], "codex exited");
    assert!(
        texts(&updates, "agent_message_chunk")
            .iter()
            .any(|text| text.contains("**Codex:** You've hit your usage limit"))
    );
}

#[test]
fn a_retried_quota_error_is_not_held() {
    let (_, reply) = turn("quota-retried");

    assert!(reply["result"]["_meta"]["dune"]["quotaError"].is_null());
}

#[test]
fn an_error_notification_may_carry_its_message_at_the_top() {
    let (updates, _) = turn("error-flat");

    assert_eq!(
        texts(&updates, "agent_message_chunk"),
        ["\n\n**Codex:** boom\n"]
    );
}

#[test]
fn a_quota_error_answering_no_turn_start_is_not_a_rejection() {
    let (_, reply) = turn("quota-stray");

    assert_eq!(reply["result"]["stopReason"], "end_turn");
    assert!(reply["result"]["_meta"].is_null());
}

fn chunks(updates: &[Value]) -> Vec<String> {
    texts(updates, "agent_message_chunk")
}

#[test]
fn a_held_quota_is_shown_when_another_turn_completes() {
    let (updates, reply) = turn("quota-foreign");

    assert!(reply["result"]["_meta"].is_null());
    assert!(
        chunks(&updates)
            .iter()
            .any(|text| text.contains("**Codex:** You've hit your usage limit"))
    );
}

#[test]
fn a_held_quota_is_shown_when_turn_start_fails_and_not_at_the_next_prompt() {
    let mut bench = Bench::open(
        &[
            ("turn-start-1", "quota-refused"),
            ("turn-start-2", "failed"),
        ],
        &json!({}),
    );
    let (updates, first) = bench.turn("hi");

    assert_eq!(first["error"]["message"], "model gone");
    assert!(
        chunks(&updates)
            .iter()
            .any(|text| text.contains("**Codex:** You've hit your usage limit"))
    );

    let (updates, second) = bench.turn("again");

    assert!(second["result"]["_meta"]["dune"]["quotaError"].is_null());
    assert!(
        !chunks(&updates)
            .iter()
            .any(|text| text.contains("usage limit"))
    );
}

#[test]
fn a_held_quota_is_shown_when_turn_start_is_refused_for_quota() {
    let (updates, reply) = turn("quota-refused-quota");

    assert_eq!(
        reply["result"]["_meta"]["dune"]["quotaError"]["message"],
        "Codex usage limit: Plan exhausted"
    );
    assert!(
        chunks(&updates)
            .iter()
            .any(|text| text.contains("**Codex:** You've hit your usage limit"))
    );
}
