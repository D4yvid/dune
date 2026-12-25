//! `dune acp codex` against a fake `codex app-server` that answers from recorded JSON-RPC.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod approval;
mod bench;
mod steer;
#[path = "../support/mod.rs"]
mod support;

use bench::{Bench, find, texts};
use dune_adapters::{AdapterError, AdapterKind, ServeOptions};
use serde_json::{Value, json};

pub const THREAD: &str = "019b4f5e-3a2c-7d81-b6e0-2f9a8c1d4e57";
pub const TURN: &str = "019b4f5e-4b10-7c22-a1d3-6e8f0b2c9d14";
const RESUMED: &str = "019b2c10-8d4e-7a93-9f21-c3b5e7d9a0f2";

/// The resume token `bench` announced.
fn resume_token(bench: &Bench) -> &Value {
    let token = bench.opened.last().unwrap();

    assert_eq!(token["sessionUpdate"], "session_info_update");

    &token["_meta"]["dune"]["resume"]
}

#[test]
fn startup_initializes_then_starts_a_thread() {
    let bench = Bench::open(&[], &json!({}));
    let sent = bench.sent(4);

    assert_eq!(bench.argv(), ["app-server"]);
    assert_eq!(sent[0]["method"], "initialize");
    assert_eq!(sent[0]["params"]["clientInfo"]["name"], "dune");
    assert!(sent[0]["params"]["clientInfo"]["version"].is_string());
    assert_eq!(sent[1], json!({"jsonrpc": "2.0", "method": "initialized"}));
    assert_eq!(sent[2]["method"], "thread/start");
    assert_eq!(
        sent[2]["params"],
        json!({
            "cwd": bench.folder(),
            "approvalPolicy": "never",
            "sandbox": "danger-full-access",
            "config": {"features": {"hooks": false}},
        })
    );
    assert_eq!(sent[3]["method"], "model/list");
    assert_eq!(resume_token(&bench), THREAD);

    let models = &bench.opened[bench.opened.len() - 2]["result"]["models"];

    assert_eq!(
        models,
        &json!({"currentModelId": "gpt-5.5-codex", "availableModels": [
            {"modelId": "gpt-5.5-codex", "name": "GPT-5.5-Codex"},
            {"modelId": "gpt-5.5", "name": "GPT-5.5"},
        ]})
    );
}

#[test]
fn a_turn_streams_message_chunks_and_completes() {
    let mut bench = Bench::open(&[("turn-start-1", "answer")], &json!({}));
    let (updates, reply) = bench.turn("hi");
    let start = bench.sent_method("turn/start");

    assert_eq!(
        start["params"],
        json!({"threadId": THREAD, "input": [{"type": "text", "text": "hi", "text_elements": []}]})
    );
    assert_eq!(texts(&updates, "agent_message_chunk"), ["Hel", "lo"]);
    assert_eq!(texts(&updates, "agent_thought_chunk"), ["A greeting."]);
    assert_eq!(
        find(&updates, "usage_update"),
        &json!({"sessionUpdate": "usage_update", "used": 8, "size": 272_000})
    );
    assert_eq!(
        reply["result"],
        json!({"stopReason": "end_turn", "usage": {"inputTokens": 3, "outputTokens": 5, "totalTokens": 8}})
    );
}

#[test]
fn a_command_item_becomes_an_execute_tool_call_with_output() {
    let mut bench = Bench::open(&[("turn-start-1", "command")], &json!({}));
    let (updates, reply) = bench.turn("run the tests");
    let call = find(&updates, "tool_call");
    let live: Vec<&Value> = updates
        .iter()
        .filter(|update| update["sessionUpdate"] == "tool_call_update")
        .collect();

    assert_eq!(call["toolCallId"], "call_1");
    assert_eq!(call["kind"], "execute");
    assert_eq!(call["title"], "cargo test");
    assert_eq!(call["status"], "in_progress");
    assert_eq!(call["rawInput"], json!({"command": "cargo test"}));
    assert_eq!(
        live[1]["content"][0]["content"]["text"],
        "running 3 tests\ntest result: ok\n"
    );

    let last = live.last().unwrap();

    assert_eq!(last["status"], "completed");
    assert_eq!(
        last["content"][0]["content"]["text"],
        "running 3 tests\ntest result: ok\n"
    );
    assert_eq!(
        find(&updates, "plan")["entries"],
        json!([
            {"content": "Run the tests", "priority": "medium", "status": "completed"},
            {"content": "Report", "priority": "medium", "status": "in_progress"},
        ])
    );
    assert_eq!(texts(&updates, "agent_message_chunk"), ["Tests pass."]);
    assert_eq!(reply["result"]["stopReason"], "end_turn");
}

#[test]
fn resume_uses_thread_resume() {
    let bench = Bench::open(&[], &json!({"resume": RESUMED}));
    let resume = bench.sent_method("thread/resume");

    assert_eq!(
        resume["params"],
        json!({
            "threadId": RESUMED,
            "cwd": bench.folder(),
            "approvalPolicy": "never",
            "sandbox": "danger-full-access",
            "config": {"features": {"hooks": false}},
        })
    );
    assert!(
        bench
            .sent(4)
            .iter()
            .all(|line| line["method"] != "thread/start")
    );
    assert_eq!(resume_token(&bench), RESUMED);
}

#[test]
fn instructions_reach_the_thread() {
    let fresh = Bench::open(&[], &json!({"instructions": "Be brief."}));
    let resumed = Bench::open(
        &[],
        &json!({"instructions": "Be brief.", "resume": RESUMED}),
    );

    assert_eq!(
        fresh.sent_method("thread/start")["params"]["developerInstructions"],
        "Be brief."
    );
    assert_eq!(
        resumed.sent_method("thread/resume")["params"]["developerInstructions"],
        "Be brief."
    );
}

#[test]
fn a_turn_start_error_fails_the_prompt() {
    let mut bench = Bench::open(&[("turn-start-1", "turn_error")], &json!({}));
    let (_, reply) = bench.turn("hi");

    assert_eq!(reply["error"]["message"], "model gpt-9 does not exist");
}

#[test]
fn a_failed_turn_shows_the_error_and_ends() {
    let mut bench = Bench::open(&[("turn-start-1", "failed")], &json!({}));
    let (updates, reply) = bench.turn("hi");

    // The error notification already showed it: the failed turn does not repeat it.
    assert_eq!(
        texts(&updates, "agent_message_chunk"),
        ["\n\n**Codex:** stream disconnected before completion\n"]
    );
    assert_eq!(reply["result"]["stopReason"], "end_turn");
}

#[test]
fn a_codex_exit_fails_the_running_prompt() {
    let mut bench = Bench::open(&[("turn-start-1", "exit")], &json!({}));
    let (_, reply) = bench.turn("hi");

    assert_eq!(reply["error"]["message"], "codex exited");
}

#[test]
fn a_missing_codex_binary_reports_not_found() {
    let empty = tempfile::tempdir().unwrap();
    let options = ServeOptions {
        search_path: Some(empty.path().as_os_str().to_owned()),
        ..ServeOptions::default()
    };

    let error = dune_adapters::serve_with(
        AdapterKind::Codex,
        options,
        std::io::empty(),
        std::io::sink(),
    )
    .unwrap_err();

    assert!(matches!(error, AdapterError::NotFound("codex")));
    assert_eq!(error.to_string(), "not found: codex");
}

#[test]
fn an_error_codex_retries_is_not_shown() {
    let mut bench = Bench::open(&[("turn-start-1", "retry")], &json!({}));
    let (updates, reply) = bench.turn("hi");

    assert_eq!(texts(&updates, "agent_message_chunk"), ["Recovered"]);
    assert_eq!(reply["result"]["stopReason"], "end_turn");
}

#[test]
fn a_missing_session_folder_is_refused() {
    support::engine::a_missing_folder_is_refused(AdapterKind::Codex);
}

#[test]
fn a_codex_that_fails_its_setup_is_reaped() {
    let (dir, mut agent) =
        support::engine::prepare(AdapterKind::Codex, &[("initialize", "initialize_error")]);

    let (_, reply) = agent.open_in(dir.path().to_str().unwrap(), &json!({}));

    assert_eq!(reply["error"]["message"], "codex initialize: not logged in");

    let pid = std::fs::read_to_string(dir.path().join("pid")).unwrap();
    let proc = std::path::PathBuf::from(format!("/proc/{}", pid.trim()));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);

    // Killed and reaped: no zombie is left behind.
    while proc.exists() {
        assert!(
            std::time::Instant::now() < deadline,
            "codex was left a zombie"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn a_codex_quota_rejection_at_turn_start_is_replayable() {
    let mut bench = Bench::open(&[("turn-start-1", "quota-start")], &json!({}));
    let (_, reply) = bench.turn("hi");
    let quota = &reply["result"]["_meta"]["dune"]["quotaError"];

    assert_eq!(reply["result"]["stopReason"], "end_turn");
    assert_eq!(quota["message"], "Codex usage limit: Plan exhausted");
    assert!(quota["reportedAt"].as_i64().is_some_and(|stamp| stamp > 0));
    assert!(reply["error"].is_null());
}

#[test]
fn a_codex_quota_notification_is_reported_on_the_failed_turn() {
    let mut bench = Bench::open(&[("turn-start-1", "quota-turn")], &json!({}));
    let (updates, reply) = bench.turn("hi");

    assert_eq!(
        reply["result"]["_meta"]["dune"]["quotaError"],
        json!({"message": "You've hit your usage limit. Try again at 7:08 PM.", "reportedAt": 1_796_240_000})
    );
    assert!(reply["result"]["_meta"]["dune"]["turnError"].is_null());
    assert_eq!(reply["result"]["stopReason"], "end_turn");
    assert!(texts(&updates, "agent_message_chunk").is_empty());
}

#[test]
fn a_failed_codex_turn_without_quota_carries_the_turn_error() {
    let mut bench = Bench::open(&[("turn-start-1", "failed")], &json!({}));
    let (_, reply) = bench.turn("hi");
    let meta = &reply["result"]["_meta"]["dune"];

    assert_eq!(
        meta["turnError"],
        json!({"source": "codex", "message": "stream disconnected before completion", "code": null})
    );
    assert!(meta["quotaError"].is_null());
}

#[test]
fn a_rate_limited_codex_error_is_not_a_quota_error() {
    let mut bench = Bench::open(&[("turn-start-1", "quota-rate")], &json!({}));
    let (_, reply) = bench.turn("hi");
    let meta = &reply["result"]["_meta"]["dune"];

    assert!(meta["quotaError"].is_null());
    assert_eq!(meta["turnError"]["code"], "rateLimitExceeded");
    assert_eq!(meta["turnError"]["source"], "codex");
}
