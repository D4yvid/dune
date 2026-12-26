//! The JSON-RPC surface of `dune mcp`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use serde_json::{Value, json};
use support::{call, context, run};

fn request(id: u32, method: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method})
}

#[test]
fn initialize_answers_with_the_protocol_version_and_tools() {
    let dir = tempfile::tempdir().unwrap();
    let answers = run(context(dir.path()), &[request(1, "initialize")]);
    let result = &answers[0]["result"];

    assert_eq!(answers[0]["id"], 1);
    assert_eq!(result["protocolVersion"], "2025-06-18");
    assert_eq!(result["capabilities"], json!({"tools": {}}));
    assert_eq!(result["serverInfo"]["name"], "dune");
    assert_eq!(result["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
}

#[test]
fn tools_list_names_the_five_tools_with_schemas() {
    let dir = tempfile::tempdir().unwrap();
    let answers = run(context(dir.path()), &[request(2, "tools/list")]);
    let tools = answers[0]["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();

    assert_eq!(
        names,
        [
            "search",
            "find_files",
            "read_range",
            "work_sync",
            "env_build"
        ]
    );

    for tool in tools {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
    }
}

#[test]
fn every_description_is_the_first_line_of_its_manual() {
    let dir = tempfile::tempdir().unwrap();
    let answers = run(context(dir.path()), &[request(2, "tools/list")]);
    let tools = answers[0]["result"]["tools"].as_array().unwrap();

    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        let manual = dune_mcp::manual(name).expect("each tool has a manual");
        let description = tool["description"].as_str().unwrap();

        assert_eq!(Some(description), manual.lines().next(), "{name}");
        assert!(
            !description.is_empty() && !description.contains('\n'),
            "{name}"
        );
        assert!(manual.lines().count() > 10, "{name} has a full manual");
    }
}

#[test]
fn a_notification_gets_no_answer() {
    let dir = tempfile::tempdir().unwrap();
    let notification = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    let answers = run(context(dir.path()), &[notification, request(3, "ping")]);

    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0]["id"], 3);
    assert_eq!(answers[0]["result"], json!({}));
}

#[test]
fn an_unknown_method_gets_method_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let answers = run(context(dir.path()), &[request(4, "resources/list")]);

    assert_eq!(answers[0]["error"]["code"], -32601);
    assert!(answers[0].get("result").is_none());
}

#[test]
fn a_tool_error_is_is_error_not_an_rpc_error() {
    let dir = tempfile::tempdir().unwrap();
    let request = json!({
        "jsonrpc": "2.0", "id": 5, "method": "tools/call",
        "params": {"name": "read_range", "arguments": {"path": "missing.txt"}},
    });

    let answers = run(context(dir.path()), &[request]);

    assert!(answers[0].get("error").is_none());
    assert_eq!(answers[0]["result"]["isError"], true);
    assert!(call(context(dir.path()), "read_range", json!({})).0);
}

#[test]
fn an_unreadable_line_gets_a_parse_error_and_the_server_goes_on() {
    use std::io::Cursor;

    let dir = tempfile::tempdir().unwrap();
    let input = format!("not json\n{}\n", request(6, "ping"));
    let mut output = Vec::new();

    dune_mcp::serve(Cursor::new(input), &mut output, context(dir.path())).unwrap();
    let lines: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();

    assert_eq!(lines[0]["error"]["code"], -32700);
    assert_eq!(lines[1]["id"], 6);
}

fn serve_bytes(input: &[u8]) -> Vec<Value> {
    let dir = tempfile::tempdir().unwrap();
    let mut output = Vec::new();

    dune_mcp::serve(
        std::io::Cursor::new(input.to_vec()),
        &mut output,
        context(dir.path()),
    )
    .unwrap();

    String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn an_over_long_line_gets_a_parse_error_and_the_server_goes_on() {
    let mut input = vec![b'x'; 3 * 1024 * 1024];

    input.extend_from_slice(b"\n{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}\n");
    let answers = serve_bytes(&input);

    assert_eq!(answers[0]["error"]["code"], -32700);
    assert_eq!(answers[0]["error"]["message"], "line too long");
    assert_eq!(answers[1]["id"], 7);
}

#[test]
fn a_line_that_is_not_utf8_gets_a_parse_error_and_the_server_goes_on() {
    let answers = serve_bytes(b"\xff\xfe\n{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"ping\"}\n");

    assert_eq!(answers[0]["error"]["code"], -32700);
    assert_eq!(answers[1]["id"], 8);
}

#[test]
fn a_request_that_is_not_an_object_gets_invalid_request() {
    let answers = serve_bytes(b"[1,2]\n5\n\"text\"\n");

    assert_eq!(answers.len(), 3);
    for answer in answers {
        assert_eq!(answer["error"]["code"], -32600);
        assert_eq!(answer["id"], Value::Null);
    }
}
