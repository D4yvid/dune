//! Steering a running Claude turn, and stopping it.

use serde_json::{Value, json};

use crate::bench::{Bench, texts, updates};

/// Prompts, and waits until the turn is visibly running.
fn running(replays: &[(&str, &str)]) -> (Bench, u64) {
    let mut bench = Bench::open(replays, &json!({}));
    let prompt = bench.running();

    (bench, prompt)
}

/// Steers the running turn with message index 3; returns the steer reply and every update up to
/// the prompt response, then that response.
fn steer_to_the_end(bench: &mut Bench, prompt: u64) -> (Value, Vec<Value>, Value) {
    let steer = bench.steer(3, "also check the docs");
    let (mut seen, reply) = bench.agent.until_response(steer);
    let (rest, response) = bench.agent.until_response(prompt);

    seen.extend(rest);

    (reply, updates(&seen), response)
}

fn position(updates: &[Value], wanted: &Value) -> usize {
    updates
        .iter()
        .position(|update| update == wanted)
        .unwrap_or_else(|| panic!("{wanted} not among {updates:?}"))
}

#[test]
fn a_steer_is_written_with_priority_next_and_reported_when_echoed() {
    let (mut bench, prompt) = running(&[("prompt-1", "open_turn"), ("steer", "steer")]);
    let (reply, updates, response) = steer_to_the_end(&mut bench, prompt);
    let uuid = reply["result"]["uuid"].as_str().unwrap().to_owned();
    let line = &bench.stdin_lines(2)[1];

    assert_eq!(
        line,
        &json!({
            "type": "user",
            "uuid": uuid,
            "priority": "next",
            "parent_tool_use_id": null,
            "message": {"role": "user", "content": [{"type": "text", "text": "also check the docs"}]},
        })
    );
    assert_eq!((uuid.len(), uuid.as_bytes()[14]), (36, b'4'));
    position(
        &updates,
        &json!({"sessionUpdate": "_dune_steer_taken", "messageIndex": 3}),
    );
    assert_eq!(texts(&updates, "agent_message_chunk"), ["Steered"]);
    assert_eq!(response["result"]["stopReason"], "end_turn");
}

#[test]
fn a_result_held_while_a_steer_is_pending_ends_after_the_steer_turn() {
    let (mut bench, prompt) = running(&[("prompt-1", "open_turn"), ("steer", "late_steer")]);
    let (_, updates, response) = steer_to_the_end(&mut bench, prompt);
    let taken = position(
        &updates,
        &json!({"sessionUpdate": "_dune_steer_taken", "messageIndex": 3}),
    );

    let steered = position(
        &updates,
        &json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Steered"}}),
    );

    // The response came after the steer's own turn, not at the first result.
    assert!(taken < steered);
    assert_eq!(response["result"]["stopReason"], "end_turn");
}

#[test]
fn a_steer_without_a_running_turn_is_refused() {
    let mut bench = Bench::open(&[], &json!({}));
    let steer = bench.steer(1, "late");
    let (_, reply) = bench.agent.until_response(steer);

    assert_eq!(reply["error"]["message"], "no turn running");
}

#[test]
fn cancel_sends_interrupt_and_ends_with_cancelled() {
    let (mut bench, prompt) = running(&[("prompt-1", "open_turn"), ("interrupt", "interrupt")]);

    bench
        .agent
        .notify("session/cancel", json!({"sessionId": bench.session}));

    let (messages, response) = bench.agent.until_response(prompt);
    let interrupt = &bench.stdin_lines(2)[1];

    assert_eq!(interrupt["type"], "control_request");
    assert_eq!(
        interrupt["request"],
        json!({"subtype": "interrupt", "cancel_queued": true})
    );
    assert_eq!(response["result"]["stopReason"], "cancelled");
    assert!(
        updates(&messages)
            .iter()
            .all(|update| update["sessionUpdate"] != "error")
    );
}

#[test]
fn a_cancelled_claude_turn_has_no_turn_error() {
    let (mut bench, prompt) = running(&[("prompt-1", "open_turn"), ("interrupt", "interrupt")]);

    bench
        .agent
        .notify("session/cancel", json!({"sessionId": bench.session}));

    let (_, response) = bench.agent.until_response(prompt);

    assert_eq!(response["result"]["stopReason"], "cancelled");
    assert!(response["result"]["_meta"]["dune"]["turnError"].is_null());
}
