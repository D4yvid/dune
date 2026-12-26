//! Helpers shared by the integration tests.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::io::Cursor;
use std::path::Path;

use dune_mcp::{Bridge, ToolContext, serve};
use serde_json::{Value, json};

/// Runs the server over the given requests and returns every answer line.
pub fn run(ctx: ToolContext, requests: &[Value]) -> Vec<Value> {
    let mut input = String::new();

    for request in requests {
        input.push_str(&request.to_string());
        input.push('\n');
    }

    let mut output = Vec::new();

    serve(Cursor::new(input), &mut output, ctx).expect("the server runs to the end of input");

    String::from_utf8(output)
        .expect("the answers are UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("each answer is JSON"))
        .collect()
}

/// Calls one tool and returns `(is_error, text)`.
pub fn call(ctx: ToolContext, tool: &str, args: Value) -> (bool, String) {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {"name": tool, "arguments": args},
    });

    let answers = run(ctx, &[request]);
    let result = &answers[0]["result"];

    (
        result["isError"].as_bool().expect("isError is a bool"),
        result["content"][0]["text"]
            .as_str()
            .expect("the content is text")
            .to_owned(),
    )
}

pub fn context(root: &Path) -> ToolContext {
    ToolContext {
        root: root.to_path_buf(),
        base: None,
        bridge: None,
    }
}

pub fn bridge_context(root: &Path, bridge: Bridge) -> ToolContext {
    ToolContext {
        bridge: Some(bridge),
        ..context(root)
    }
}

pub fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);

    std::fs::create_dir_all(path.parent().expect("a parent")).expect("create dirs");
    std::fs::write(path, content).expect("write the file");
}
