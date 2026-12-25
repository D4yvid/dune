#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use serde_json::json;
use support::{chunks, start};

#[test]
fn malformed_input_never_ends_the_adapter() {
    let mut agent = start();
    let skipped: [&[u8]; 8] = [
        b"not json\n",
        b"[1, 2]\n",
        b"\"a string\"\n",
        b"\xff\xfe\xfd\n",
        b"{\"method\": \"x\"}\n",
        b"{\"id\": null, \"method\": \"initialize\"}\n",
        b"{\"id\": {\"a\": 1}, \"method\": \"initialize\"}\n",
        b"\n",
    ];

    for line in skipped {
        agent.send_bytes(line);
    }

    // A request that has an id but no method is the one malformed case that is answered.
    agent.send_bytes(b"{\"jsonrpc\": \"2.0\", \"id\": 5}\n");
    agent.send_bytes(b"{\"jsonrpc\": \"2.0\", \"id\": \"x\", \"params\": 1}\n");

    let invalid = agent.next();
    let invalid_text = agent.next();

    assert_eq!(invalid["id"], 5);
    assert_eq!(invalid["error"]["code"], -32600);
    assert_eq!(invalid_text["id"], "x");
    assert_eq!(invalid_text["error"]["code"], -32600);

    let reply = agent.initialize();

    assert_eq!(reply["result"]["protocolVersion"], 1);
    agent.finish().unwrap();
}

#[test]
fn a_prompt_during_a_turn_is_refused_and_a_cancel_still_ends_the_turn() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let first = agent.prompt(&session, "sleep 30");
    let second = agent.prompt(&session, "hi");
    let (_, refused) = agent.until_response(second);

    assert_eq!(refused["error"]["message"], "a turn is already running");
    agent.notify("session/cancel", json!({"sessionId": session}));

    let (messages, reply) = agent.until_response(first);

    assert_eq!(reply["result"]["stopReason"], "cancelled");
    assert!(
        !chunks(&messages)
            .iter()
            .any(|chunk| chunk.starts_with("echo"))
    );

    let (after, done) = agent.turn(&session, "again");

    assert_eq!(chunks(&after), ["echo: again"]);
    assert_eq!(done["result"]["stopReason"], "end_turn");
    agent.finish().unwrap();
}

#[test]
fn a_steer_accepted_before_a_cancel_is_still_delivered() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let turn = agent.prompt(&session, "sleep 30");
    let steer = agent.request(
        "_dune/steer",
        json!({"sessionId": session, "messageIndex": 9,
               "prompt": [{"type": "text", "text": "late"}]}),
    );

    agent.notify("session/cancel", json!({"sessionId": session}));

    let (steered, accepted) = agent.until_response(steer);
    let (messages, reply) = agent.until_response(turn);
    let all: Vec<_> = steered.into_iter().chain(messages).collect();

    assert!(accepted.get("error").is_none(), "{accepted}");
    assert_eq!(reply["result"]["stopReason"], "cancelled");
    assert!(
        chunks(&all).contains(&"steered: late".to_owned()),
        "{all:?}"
    );

    agent.finish().unwrap();
}

#[test]
fn a_steer_during_a_pending_ask_is_refused() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let turn = agent.prompt(&session, "ask");
    let _token = agent.next_update();
    let request = agent.next();
    let steer = agent.request(
        "_dune/steer",
        json!({"sessionId": session, "prompt": [{"type": "text", "text": "x"}]}),
    );
    let (_, refused) = agent.until_response(steer);

    assert_eq!(
        refused["error"]["message"],
        "there is no running turn to steer"
    );

    agent.send(&json!({"jsonrpc": "2.0", "id": request["id"],
        "result": {"outcome": {"outcome": "selected", "optionId": "allow"}}}));

    assert_eq!(chunks(&agent.until_response(turn).0), ["answer: allow"]);
    agent.finish().unwrap();
}
