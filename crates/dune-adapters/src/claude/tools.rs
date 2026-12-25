// Adapted from moe (crates/moe-adapters/src/claude.rs), AGPL-3.0-only.
//! Claude Code tool calls as ACP: kinds, titles, diffs, results and the TodoWrite plan.

use serde_json::{Value, json};

use crate::mcp_label::mcp_label;

pub(super) fn tool_kind(name: &str) -> &'static str {
    match name {
        "Bash" | "BashOutput" | "KillShell" | "REPL" => "execute",
        "Read" | "NotebookRead" => "read",
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => "edit",
        "Grep" | "Glob" | "LS" => "search",
        "WebFetch" | "WebSearch" => "fetch",
        _ => "other",
    }
}

/// `mcp__<server>__<tool>` → (server, tool); the server may hold single underscores.
fn mcp_parts(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix("mcp__")?
        .rsplit_once("__")
        .filter(|(server, tool)| !server.is_empty() && !tool.is_empty())
}

/// `display` is the CLI's `tool_use_meta[].display_name` for the call, when it sent one.
pub(super) fn tool_title(name: &str, input: &Value, display: Option<&str>) -> String {
    let text = |key: &str| input[key].as_str().unwrap_or_default().to_owned();

    match name {
        "Bash" => input["description"]
            .as_str()
            .map_or_else(|| text("command"), str::to_owned),
        "Read" | "Edit" | "MultiEdit" | "Write" => format!("{name} {}", text("file_path")),
        "Grep" | "Glob" => format!("{name} {}", text("pattern")),
        "WebFetch" => format!("Fetch {}", text("url")),
        "WebSearch" => format!("Search {}", text("query")),
        "Task" | "Agent" => format!("Agent: {}", text("description")),
        // Code Mode: one JavaScript script per call; its description says what it does.
        "REPL" => input["description"].as_str().unwrap_or("Script").to_owned(),
        other => mcp_parts(other).map_or_else(
            || other.to_owned(),
            |(server, tool)| mcp_label(server, tool, display),
        ),
    }
}

/// ACP tool-call content for edits: diffs from the tool input.
fn edit_content(name: &str, input: &Value) -> Vec<Value> {
    let path = input["file_path"].as_str().unwrap_or_default();
    let diff = |old: &Value, new: &Value| json!({"type": "diff", "path": path, "oldText": old, "newText": new});

    match name {
        "Edit" => vec![diff(&input["old_string"], &input["new_string"])],
        "Write" => vec![diff(&Value::Null, &input["content"])],
        "MultiEdit" => input["edits"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|edit| diff(&edit["old_string"], &edit["new_string"]))
            .collect(),
        _ => Vec::new(),
    }
}

/// ACP `tool_call` for the `tool_use` block `block` of the assistant message `message`. MCP calls
/// carry their server in `_meta.dune.server` and the CLI's display name in the title.
pub(super) fn tool_call(message: &Value, block: &Value) -> Value {
    let name = block["name"].as_str().unwrap_or_default();
    let input = &block["input"];
    let display = message["tool_use_meta"]
        .as_array()
        .and_then(|metas| metas.iter().find(|meta| meta["id"] == block["id"]))
        .and_then(|meta| meta["display_name"].as_str());

    // A Code Mode script shows as its code, like a command.
    let raw = if name == "REPL" {
        json!({"command": input["code"], "description": input["description"]})
    } else {
        input.clone()
    };

    let mut call = json!({
        "sessionUpdate": "tool_call",
        "toolCallId": block["id"],
        "title": tool_title(name, input, display),
        "kind": tool_kind(name),
        "status": "in_progress",
        "rawInput": raw,
        "content": edit_content(name, input),
    });

    if let Some((server, tool)) = mcp_parts(name) {
        call["_meta"] = json!({"dune": {"server": server.replace('_', " "), "tool": tool}});
    }

    call
}

/// `TodoWrite` input → ACP `plan`.
pub(super) fn plan(input: &Value) -> Value {
    let entries: Vec<Value> = input["todos"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|todo| json!({"content": todo["content"], "priority": "medium", "status": todo["status"]}))
        .collect();

    json!({"sessionUpdate": "plan", "entries": entries})
}

/// Tool result content (a string or blocks) → ACP tool content.
fn result_content(content: &Value) -> Vec<Value> {
    let text = |text: &Value| json!({"type": "content", "content": {"type": "text", "text": text}});

    match content {
        Value::String(_) => vec![text(content)],
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| match block["type"].as_str() {
                Some("text") => Some(text(&block["text"])),
                Some("image") => Some(json!({"type": "content", "content": {
                    "type": "image",
                    "mimeType": block["source"]["media_type"],
                    "data": block["source"]["data"],
                }})),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// A `tool_result` block → `tool_call_update`. The diff the call showed stays; the output goes in
/// `rawOutput`, and in `content` only for images and failures.
pub(super) fn tool_result(block: &Value) -> Value {
    let failed = block["is_error"].as_bool().unwrap_or(false);
    let status = if failed { "failed" } else { "completed" };
    let mut update = json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": block["tool_use_id"],
        "status": status,
    });

    let content = result_content(&block["content"]);

    if content.is_empty() {
        return update;
    }

    let output: Vec<&str> = content
        .iter()
        .filter_map(|item| item["content"]["text"].as_str())
        .collect();

    update["rawOutput"] = json!({"output": output.join("\n")});

    if failed
        || content
            .iter()
            .any(|item| item["content"]["type"] == "image")
    {
        update["content"] = json!(content);
    }

    update
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_kinds_and_titles() {
        assert_eq!(tool_kind("Bash"), "execute");
        assert_eq!(tool_kind("MultiEdit"), "edit");
        assert_eq!(tool_kind("Glob"), "search");
        assert_eq!(tool_kind("WebSearch"), "fetch");
        assert_eq!(tool_kind("Task"), "other");
        assert_eq!(
            tool_title(
                "Bash",
                &json!({"command": "ls", "description": "List"}),
                None
            ),
            "List"
        );
        assert_eq!(
            tool_title("Read", &json!({"file_path": "/a"}), None),
            "Read /a"
        );
        assert_eq!(
            tool_title("mcp__backboard__add_task", &json!({}), None),
            "backboard: add task"
        );
        assert_eq!(
            tool_title(
                "mcp__claude_ai_Linear__list_issues",
                &json!({}),
                Some("Find issues")
            ),
            "claude ai Linear: Find issues"
        );
    }

    #[test]
    fn mcp_calls_read_tool_use_meta() {
        let message = json!({"tool_use_meta": [{"id": "t2", "display_name": "Fetch an order"}]});
        let call = tool_call(
            &message,
            &json!({"type": "tool_use", "id": "t2", "name": "mcp__acme_orders__get_order", "input": {}}),
        );

        assert_eq!(call["title"], "acme orders: Fetch an order");
        assert_eq!(
            call["_meta"]["dune"],
            json!({"server": "acme orders", "tool": "get_order"})
        );
    }

    #[test]
    fn edits_carry_diffs_and_failures_carry_content() {
        let multi = json!({"file_path": "a", "edits": [{"old_string": "x", "new_string": "y"}]});

        assert_eq!(edit_content("MultiEdit", &multi)[0]["newText"], "y");
        assert_eq!(
            edit_content("Write", &json!({"content": "z"}))[0]["oldText"],
            Value::Null
        );

        let failed = tool_result(&json!({"tool_use_id": "t", "content": "boom", "is_error": true}));

        assert_eq!(failed["status"], "failed");
        assert_eq!(failed["content"][0]["content"]["text"], "boom");

        let image =
            json!([{"type": "image", "source": {"media_type": "image/png", "data": "AA=="}}]);

        assert_eq!(
            result_content(&image)[0]["content"]["mimeType"],
            "image/png"
        );
    }
}
