//! An approval Codex asks for becomes `session/request_permission`, and the answer goes back.

use serde_json::json;

use crate::bench::Bench;

#[test]
fn an_approval_request_is_forwarded_and_answered() {
    let mut bench = Bench::open(
        &[("turn-start-1", "approval"), ("answered", "answered")],
        &json!({}),
    );

    let prompt = bench.prompt("clean up");

    let ask = loop {
        let message = bench.agent.next();

        if message["method"] == "session/request_permission" {
            break message;
        }
    };

    let tool_call = &ask["params"]["toolCall"];

    assert_eq!(tool_call["toolCallId"], "call_7");
    assert_eq!(tool_call["title"], "rm -rf target");
    assert_eq!(tool_call["kind"], "execute");
    assert_eq!(tool_call["rawInput"], json!({"command": "rm -rf target"}));
    assert_eq!(tool_call["_meta"]["dune"]["tool"], "Bash");

    bench.agent.send(&json!({
        "jsonrpc": "2.0",
        "id": ask["id"],
        "result": {"outcome": {"outcome": "selected", "optionId": "always"}},
    }));

    let (_, response) = bench.agent.until_response(prompt);
    let answer = bench
        .sent(6)
        .into_iter()
        .find(|line| line.get("result").is_some())
        .unwrap();

    assert_eq!(
        answer,
        json!({"jsonrpc": "2.0", "id": 0, "result": {"decision": "acceptForSession"}})
    );
    assert_eq!(response["result"]["stopReason"], "end_turn");
}
