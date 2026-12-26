//! `dune acp claude` against a fake `claude` that replays recorded stream-json.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod bench;
mod choice;
mod own_turn;
mod permission;
mod steer;
#[path = "../support/mod.rs"]
mod support;

use bench::{Bench, find, texts};
use dune_adapters::{AdapterError, AdapterKind, ServeOptions};
use serde_json::json;

const SESSION_ID: &str = "5d0c3a8e-1f2b-4c6d-9e7a-0b1c2d3e4f50";

/// The arguments every start carries, in order, before the session's own.
fn stream_json_args() -> Vec<String> {
    [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--permission-prompt-tool",
        "stdio",
        "--allow-dangerously-skip-permissions",
        "--replay-user-messages",
    ]
    .map(str::to_owned)
    .to_vec()
}

fn args(tail: &[&str]) -> Vec<String> {
    let mut all = stream_json_args();

    all.extend(tail.iter().map(|arg| (*arg).to_owned()));

    all
}

/// `argv` with the MCP config file's own path (a fresh temp file) shown as `<mcp>`.
fn shown(argv: Vec<String>) -> Vec<String> {
    let mut hide = false;

    argv.into_iter()
        .map(|arg| {
            let out = if hide {
                "<mcp>".to_owned()
            } else {
                arg.clone()
            };

            hide = arg == "--mcp-config";

            out
        })
        .collect()
}

#[test]
fn a_streamed_answer_becomes_message_chunks() {
    let mut bench = Bench::open(&[("prompt-1", "answer")], &json!({}));
    let (updates, reply) = bench.turn("hi");

    assert_eq!(texts(&updates, "agent_message_chunk"), ["Hel", "lo"]);
    assert_eq!(texts(&updates, "agent_thought_chunk"), ["A greeting."]);
    assert_eq!(
        reply["result"],
        json!({"stopReason": "end_turn", "usage": {"inputTokens": 3, "outputTokens": 5, "totalTokens": 8}})
    );
    assert_eq!(bench.stdin_lines(1)[0]["type"], "user");

    let limit = updates
        .iter()
        .find(|update| update["_meta"]["dune"]["rateLimit"].is_object())
        .unwrap();

    assert_eq!(limit["sessionUpdate"], "session_info_update");
    assert_eq!(limit["_meta"]["dune"]["rateLimit"]["status"], "allowed");
}

#[test]
fn a_bash_tool_call_maps_to_execute_with_its_command_as_title() {
    let mut bench = Bench::open(&[("prompt-1", "bash")], &json!({}));
    let (updates, reply) = bench.turn("run the tests");
    let call = find(&updates, "tool_call");
    let result = find(&updates, "tool_call_update");

    assert_eq!(call["toolCallId"], "toolu_01");
    assert_eq!(call["kind"], "execute");
    assert_eq!(call["title"], "cargo test");
    assert_eq!(call["status"], "in_progress");
    assert_eq!(call["rawInput"], json!({"command": "cargo test"}));
    assert_eq!(result["toolCallId"], "toolu_01");
    assert_eq!(result["status"], "completed");
    assert_eq!(result["rawOutput"], json!({"output": "test result: ok"}));
    assert_eq!(texts(&updates, "agent_message_chunk"), ["Tests pass."]);
    assert_eq!(reply["result"]["stopReason"], "end_turn");
}

#[test]
fn todo_write_becomes_a_plan() {
    let mut bench = Bench::open(&[("prompt-1", "todo")], &json!({}));
    let (updates, _) = bench.turn("plan it");

    assert_eq!(
        find(&updates, "plan")["entries"],
        json!([
            {"content": "Read the code", "priority": "medium", "status": "completed"},
            {"content": "Fix the bug", "priority": "medium", "status": "in_progress"},
        ])
    );
    assert!(
        updates
            .iter()
            .all(|update| update["sessionUpdate"] != "tool_call")
    );
}

#[test]
fn the_session_id_from_init_is_the_resume_token() {
    let mut bench = Bench::open(&[("prompt-1", "answer")], &json!({}));
    let (updates, _) = bench.turn("hi");
    let token = updates
        .iter()
        .find(|update| update["_meta"]["dune"]["resume"].is_string())
        .unwrap();

    assert_eq!(token["sessionUpdate"], "session_info_update");
    assert_eq!(token["_meta"]["dune"]["resume"], SESSION_ID);
}

#[test]
fn resume_passes_the_token_as_resume() {
    let meta = json!({"model": "sonnet", "permission_mode": "plan", "resume": SESSION_ID});
    let bench = Bench::open(&[], &meta);

    assert_eq!(
        shown(bench.argv()),
        args(&[
            "--model",
            "sonnet",
            "--permission-mode",
            "plan",
            "--resume",
            SESSION_ID,
            "--thinking-display",
            "summarized",
            "--mcp-config",
            "<mcp>",
            "--strict-mcp-config",
            "--setting-sources",
            "project,local",
        ])
    );
}

#[test]
fn instructions_are_appended_to_the_system_prompt() {
    let bench = Bench::open(&[], &json!({"instructions": "Be brief."}));

    assert_eq!(
        shown(bench.argv()),
        args(&[
            "--permission-mode",
            "bypassPermissions",
            "--thinking-display",
            "summarized",
            "--mcp-config",
            "<mcp>",
            "--strict-mcp-config",
            "--setting-sources",
            "project,local",
            "--append-system-prompt",
            "Be brief.",
        ])
    );
}

#[test]
fn without_instructions_no_system_prompt_is_appended() {
    let bench = Bench::open(&[], &json!({"instructions": ""}));

    assert!(!bench.argv().contains(&"--append-system-prompt".to_owned()));
}

#[test]
fn an_error_result_becomes_an_error_update() {
    let mut bench = Bench::open(&[("prompt-1", "error")], &json!({}));
    let (updates, reply) = bench.turn("hi");

    assert_eq!(
        find(&updates, "error")["message"],
        "API Error: 529 overloaded_error"
    );
    assert_eq!(reply["result"]["stopReason"], "end_turn");
}

#[test]
fn a_missing_claude_binary_reports_not_found() {
    let empty = tempfile::tempdir().unwrap();
    let options = ServeOptions {
        search_path: Some(empty.path().as_os_str().to_owned()),
        ..ServeOptions::default()
    };

    let error = dune_adapters::serve_with(
        AdapterKind::Claude,
        options,
        std::io::empty(),
        std::io::sink(),
    )
    .unwrap_err();

    assert!(matches!(error, AdapterError::NotFound("claude-code")));
    assert_eq!(error.to_string(), "not found: claude-code");
}

#[test]
fn a_missing_session_folder_is_refused() {
    support::engine::a_missing_folder_is_refused(AdapterKind::Claude);
}

#[test]
fn a_failed_claude_result_carries_the_turn_error() {
    let mut bench = Bench::open(&[("prompt-1", "plan-limit")], &json!({}));
    let (_, reply) = bench.turn("hi");
    let error = &reply["result"]["_meta"]["dune"]["turnError"];

    assert_eq!(reply["result"]["stopReason"], "end_turn");
    assert_eq!(error["source"], "claude");
    assert_eq!(error["status"], 429);
    assert_eq!(error["noStopReason"], false);
    assert!(error["message"].as_str().unwrap().contains("resets"));
    assert!(dune_core::quota::turn_sleep(&reply["result"], None, 1_796_240_100).is_some());
}

#[test]
fn an_overloaded_result_carries_its_message_and_no_status() {
    let mut bench = Bench::open(&[("prompt-1", "error")], &json!({}));
    let (_, reply) = bench.turn("hi");
    let error = &reply["result"]["_meta"]["dune"]["turnError"];

    assert_eq!(error["message"], "API Error: 529 overloaded_error");
    assert_eq!(error["status"], json!(null));
    assert_eq!(error["noStopReason"], false);
    assert!(dune_core::quota::turn_sleep(&reply["result"], None, 1_796_240_100).is_none());
}
