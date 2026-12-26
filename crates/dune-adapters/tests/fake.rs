#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::{Duration, Instant};

use serde_json::json;
use support::{chunks, start};

#[test]
fn initialize_advertises_no_session_load() {
    let mut agent = start();
    let reply = agent.initialize();

    assert_eq!(reply["result"]["protocolVersion"], 1);
    assert_eq!(reply["result"]["agentCapabilities"]["loadSession"], false);
    assert_eq!(
        reply["result"]["agentCapabilities"]["promptCapabilities"],
        json!({"image": true, "audio": false, "embeddedContext": true})
    );
    assert_eq!(reply["result"]["agentInfo"]["name"], "dune-fake");
    assert_eq!(reply["result"]["authMethods"], json!([]));
    agent.finish().unwrap();
}

#[test]
fn an_unknown_request_gets_method_not_supported() {
    let mut agent = start();
    let id = agent.request("session/teleport", json!({}));
    let (_, reply) = agent.until_response(id);

    assert_eq!(reply["error"]["code"], -32601);
    assert_eq!(
        reply["error"]["message"],
        "method not supported: session/teleport"
    );
    agent.notify("session/teleport", json!({}));
    agent.finish().unwrap();
}

#[test]
fn the_first_session_announces_a_resume_token() {
    let mut agent = start();

    agent.initialize();

    let id = agent.request("session/new", json!({"cwd": "/work"}));
    let (_, reply) = agent.until_response(id);
    let update = agent.next_update();

    assert_eq!(reply["result"]["sessionId"], "fake-1");
    assert_eq!(update["sessionUpdate"], "session_info_update");
    assert_eq!(update["_meta"]["dune"]["resume"], "fake-1");
    agent.finish().unwrap();
}

#[test]
fn any_text_is_echoed_with_a_completed_read_tool_call() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let _token = agent.next_update();
    let (messages, reply) = agent.turn(&session, "hi");
    let updates: Vec<_> = messages
        .iter()
        .map(|message| message["params"]["update"].clone())
        .collect();

    assert_eq!(updates[0]["sessionUpdate"], "agent_message_chunk");
    assert_eq!(
        updates[0]["content"],
        json!({"type": "text", "text": "echo: hi"})
    );
    assert_eq!(updates[1]["sessionUpdate"], "tool_call");
    assert_eq!(updates[1]["kind"], "read");
    assert_eq!(updates[1]["title"], "Read README.md");
    assert_eq!(updates[2]["sessionUpdate"], "tool_call_update");
    assert_eq!(updates[2]["status"], "completed");
    assert_eq!(updates[1]["toolCallId"], updates[2]["toolCallId"]);
    assert_eq!(messages[0]["params"]["sessionId"], session);
    assert_eq!(reply["result"]["stopReason"], "end_turn");
    agent.finish().unwrap();
}

#[test]
fn a_resumed_session_echoes_the_token_on_its_first_prompt_only() {
    let mut agent = start();
    let session = agent.open(&json!({"resume": "fake-7"}));
    let (first, _) = agent.turn(&session, "a");
    let (second, _) = agent.turn(&session, "b");

    assert_eq!(chunks(&first), ["resumed fake-7", "echo: a"]);
    assert_eq!(chunks(&second), ["echo: b"]);
    agent.finish().unwrap();
}

#[test]
fn sleep_ticks_once_per_second() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let started = Instant::now();
    let (messages, reply) = agent.turn(&session, "sleep 2");

    assert!(started.elapsed() >= Duration::from_millis(1800));
    assert_eq!(chunks(&messages), ["tick 1", "tick 2"]);
    assert_eq!(reply["result"]["stopReason"], "end_turn");
    agent.finish().unwrap();
}

#[test]
fn a_steer_joins_the_running_sleep() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let turn = agent.prompt(&session, "sleep 3");
    let steer = agent.request(
        "_dune/steer",
        json!({"sessionId": session, "messageIndex": 4,
               "prompt": [{"type": "text", "text": "change course"}]}),
    );

    let (steered, reply) = agent.until_response(steer);
    let (messages, end) = agent.until_response(turn);
    let all: Vec<_> = steered.into_iter().chain(messages).collect();
    let taken = all
        .iter()
        .find(|message| message["params"]["update"]["sessionUpdate"] == "_dune_steer_taken")
        .unwrap();

    assert!(reply.get("error").is_none(), "{reply}");
    assert_eq!(taken["params"]["update"]["messageIndex"], 4);
    assert!(chunks(&all).contains(&"steered: change course".to_owned()));
    assert_eq!(end["result"]["stopReason"], "end_turn");
    agent.finish().unwrap();
}

#[test]
fn a_steer_without_a_running_turn_is_refused() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let id = agent.request(
        "_dune/steer",
        json!({"sessionId": session, "prompt": [{"type": "text", "text": "x"}]}),
    );

    let (_, reply) = agent.until_response(id);

    assert_eq!(
        reply["error"]["message"], "there is no running turn to steer",
        "{reply}"
    );
    agent.finish().unwrap();
}

#[test]
fn cancel_ends_a_sleeping_turn() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let turn = agent.prompt(&session, "sleep 30");

    agent.notify("session/cancel", json!({"sessionId": session}));

    let (_, reply) = agent.until_response(turn);

    assert_eq!(reply["result"]["stopReason"], "cancelled");
    agent.finish().unwrap();
}

#[test]
fn flood_writes_one_line_of_that_many_mib() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let _token = agent.next_update();
    let id = agent.prompt(&session, "flood 2");
    let line = agent.next_raw();

    assert!(line.len() > 2 << 20, "{}", line.len());
    assert!(line.len() < (2 << 20) + 1024);
    assert_eq!(
        agent.until_response(id).1["result"]["stopReason"],
        "end_turn"
    );
    agent.finish().unwrap();
}

#[test]
fn ask_requests_permission_and_echoes_the_answer() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let turn = agent.prompt(&session, "ask");
    let _token = agent.next_update();
    let request = agent.next();
    let options: Vec<_> = request["params"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|option| option["optionId"].as_str().unwrap().to_owned())
        .collect();

    assert_eq!(request["method"], "session/request_permission");
    assert_eq!(options, ["allow", "always", "reject"]);

    agent.send(&json!({"jsonrpc": "2.0", "id": request["id"],
        "result": {"outcome": {"outcome": "selected", "optionId": "always"}}}));

    let (messages, reply) = agent.until_response(turn);

    assert_eq!(chunks(&messages), ["answer: always"]);
    assert_eq!(reply["result"]["stopReason"], "end_turn");
    agent.finish().unwrap();
}

#[test]
fn a_cancelled_permission_is_echoed_as_cancelled() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let turn = agent.prompt(&session, "ask");
    let _token = agent.next_update();
    let request = agent.next();

    agent.send(&json!({"jsonrpc": "2.0", "id": request["id"],
        "result": {"outcome": {"outcome": "cancelled"}}}));

    assert_eq!(chunks(&agent.until_response(turn).0), ["answer: cancelled"]);
    agent.finish().unwrap();
}

#[test]
fn instructions_echo_what_session_new_received() {
    let mut agent = start();
    let with = agent.open(&json!({"instructions": "Agent-used: x"}));
    let (messages, _) = agent.turn(&with, "instructions");

    assert_eq!(chunks(&messages), ["Agent-used: x"]);
    agent.finish().unwrap();

    let mut agent = start();
    let without = agent.open(&json!({}));
    let (messages, _) = agent.turn(&without, "instructions");

    assert_eq!(chunks(&messages), [""]);
    agent.finish().unwrap();
}

#[test]
fn a_prompt_for_an_unknown_session_is_an_error() {
    let mut agent = start();

    agent.initialize();

    let (_, reply) = agent.turn("nope", "hi");

    assert_eq!(reply["error"]["message"], "unknown session nope");
    agent.finish().unwrap();
}

#[test]
fn pwd_says_where_the_agent_runs() {
    let mut agent = start();
    let session = agent.open(&json!({}));
    let (messages, _) = agent.turn(&session, "pwd");
    let here = std::env::current_dir().unwrap();

    assert_eq!(chunks(&messages), [format!("cwd: {}", here.display())]);
    agent.finish().unwrap();
}
