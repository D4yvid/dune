//! Claude can start a turn of its own (a background task ended); a dune prompt is answered only
//! by the turn that took it in.

use serde_json::json;

use crate::bench::{Bench, texts, updates};

#[test]
fn a_prompt_is_answered_by_its_own_turn_not_by_one_claude_started_itself() {
    let mut bench = Bench::open(&[("prompt-1", "self_started")], &json!({}));
    let (updates, reply) = bench.turn("hi");

    // The self-started turn still streams, and its result answers nobody.
    assert_eq!(
        texts(&updates, "agent_message_chunk"),
        ["The tests finished.", "Answer"]
    );
    assert_eq!(reply["result"]["usage"]["outputTokens"], 5);
    assert_eq!(reply["result"]["stopReason"], "end_turn");
}

#[test]
fn the_prompt_line_carries_the_uuid_its_echo_is_matched_by() {
    let mut bench = Bench::open(&[("prompt-1", "answer")], &json!({}));

    bench.turn("hi");

    let line = &bench.stdin_lines(1)[0];
    let uuid = line["uuid"].as_str().unwrap();

    assert_eq!((uuid.len(), uuid.as_bytes()[14]), (36, b'4'));
    assert_eq!(
        line["message"],
        json!({"role": "user", "content": [{"type": "text", "text": "hi"}]})
    );
}

#[test]
fn a_cancel_before_claude_takes_the_prompt_in_answers_cancelled() {
    let replays = [("prompt-1", "self_running"), ("interrupt", "interrupt")];
    let mut bench = Bench::open(&replays, &json!({}));
    let prompt = bench.prompt("hi");

    // Claude's own turn is streaming; the prompt waits behind it.
    bench.updates_until("agent_message_chunk");
    bench
        .agent
        .notify("session/cancel", json!({"sessionId": bench.session}));

    let (messages, response) = bench.agent.until_response(prompt);

    assert_eq!(response["result"]["stopReason"], "cancelled");
    assert!(
        updates(&messages)
            .iter()
            .all(|update| update["sessionUpdate"] != "error")
    );
}
