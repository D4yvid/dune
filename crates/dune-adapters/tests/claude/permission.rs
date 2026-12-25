//! Claude's `can_use_tool` becomes `session/request_permission`, and the answer goes back.

use serde_json::json;

use crate::bench::Bench;

#[test]
fn a_permission_request_is_asked_and_the_answer_written_back() {
    let meta = json!({"permission_mode": "acceptEdits"});
    let mut bench = Bench::open(&[("prompt-1", "permission"), ("answered", "end")], &meta);
    let prompt = bench.prompt("list the files");

    let ask = loop {
        let message = bench.agent.next();

        if message["method"] == "session/request_permission" {
            break message;
        }
    };

    let tool_call = &ask["params"]["toolCall"];

    assert_eq!(tool_call["toolCallId"], "toolu_03");
    assert_eq!(tool_call["title"], "ls");
    assert_eq!(tool_call["kind"], "execute");
    assert_eq!(tool_call["_meta"]["dune"]["tool"], "Bash");

    bench.agent.send(&json!({
        "jsonrpc": "2.0",
        "id": ask["id"],
        "result": {"outcome": {"outcome": "selected", "optionId": "allow"}},
    }));

    let (_, response) = bench.agent.until_response(prompt);

    assert_eq!(response["result"]["stopReason"], "end_turn");
    assert_eq!(
        bench.stdin_lines(2)[1],
        json!({"type": "control_response", "response": {
            "subtype": "success",
            "request_id": "req_01",
            "response": {"behavior": "allow", "updatedInput": {"command": "ls"}},
        }})
    );
}
