//! Steering a running Codex turn, and stopping it.

use serde_json::json;

use crate::bench::{Bench, texts, updates};
use crate::{THREAD, TURN};

/// Prompts, and waits until the turn is visibly running.
fn running(replays: &[(&str, &str)]) -> (Bench, u64) {
    let mut bench = Bench::open(replays, &json!({}));
    let prompt = bench.running();

    (bench, prompt)
}

#[test]
fn steer_sends_turn_steer_with_the_running_turn_id() {
    let (mut bench, prompt) = running(&[("turn-start-1", "open_turn"), ("turn-steer", "steer")]);
    let steer = bench.steer(3, "also check the docs");
    let (mut seen, reply) = bench.agent.until_response(steer);
    let (rest, response) = bench.agent.until_response(prompt);

    assert_eq!(
        bench.sent_method("turn/steer")["params"],
        json!({
            "threadId": THREAD,
            "input": [{"type": "text", "text": "also check the docs", "text_elements": []}],
            "expectedTurnId": TURN,
        })
    );
    assert_eq!(reply["result"], json!({"turnId": TURN}));
    // Taken when Codex accepts it, before the steer is answered.
    assert_eq!(
        updates(&seen).last().unwrap(),
        &json!({"sessionUpdate": "_dune_steer_taken", "messageIndex": 3})
    );

    seen.extend(rest);

    assert_eq!(texts(&updates(&seen), "agent_message_chunk"), ["Steered"]);
    assert_eq!(response["result"]["stopReason"], "end_turn");
}

#[test]
fn steer_without_a_running_turn_is_refused() {
    let mut bench = Bench::open(&[], &json!({}));
    let steer = bench.steer(1, "late");
    let (seen, reply) = bench.agent.until_response(steer);

    assert_eq!(reply["error"]["message"], "no turn running");
    assert!(updates(&seen).is_empty());
    assert!(
        bench
            .sent(4)
            .iter()
            .all(|line| line["method"] != "turn/steer")
    );
}

#[test]
fn cancel_interrupts_the_turn() {
    let (mut bench, prompt) = running(&[
        ("turn-start-1", "open_turn"),
        ("turn-interrupt", "interrupt"),
    ]);

    bench
        .agent
        .notify("session/cancel", json!({"sessionId": bench.session}));

    let (_, response) = bench.agent.until_response(prompt);

    assert_eq!(
        bench.sent_method("turn/interrupt")["params"],
        json!({"threadId": THREAD, "turnId": TURN})
    );
    assert_eq!(response["result"]["stopReason"], "cancelled");
}

#[test]
fn a_second_prompt_while_a_turn_runs_is_refused() {
    let (mut bench, _) = running(&[("turn-start-1", "open_turn")]);
    let second = bench.prompt("again");
    let (_, reply) = bench.agent.until_response(second);

    assert_eq!(reply["error"]["message"], "a turn is already running");
}
