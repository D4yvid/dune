// Adapted from moe (crates/moe-adapters/src/codex.rs), AGPL-3.0-only.
//! Codex thread items as ACP tool calls and message chunks.

use serde_json::{Value, json};

use super::command::{command_label, display_command};
use super::translate::Translate;
use crate::mcp_label::mcp_label;

/// How much of a running command's output is sent live.
const LIVE_OUTPUT: usize = 16 << 10;

/// How far a buffered output may grow past `LIVE_OUTPUT` before it is cut back to it.
const SLACK: usize = 4 << 10;

/// The last `max` bytes of `text`, from a char boundary.
fn tail(text: &str, max: usize) -> &str {
    let mut from = text.len().saturating_sub(max);

    while !text.is_char_boundary(from) {
        from += 1;
    }

    &text[from..]
}

/// A finished item's ACP status; `in_progress` while it runs.
fn status(item: &Value) -> &'static str {
    match item["status"].as_str() {
        Some("completed") if item["exitCode"].as_i64().unwrap_or(0) != 0 => "failed",
        Some("completed") => "completed",
        Some("failed" | "declined") => "failed",
        _ => "in_progress",
    }
}

fn text_content(text: &str) -> Value {
    json!([{"type": "content", "content": {"type": "text", "text": text}}])
}

/// `turn/plan/updated` steps → ACP plan entries.
pub(super) fn plan(params: &Value) -> Value {
    let entries: Vec<Value> = params["plan"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|step| {
            let status = match step["status"].as_str() {
                Some("completed") => "completed",
                Some("inProgress" | "in_progress") => "in_progress",
                _ => "pending",
            };

            json!({"content": step["step"], "priority": "medium", "status": status})
        })
        .collect();

    json!({"sessionUpdate": "plan", "entries": entries})
}

impl Translate {
    /// Each delta resends the output so far: only its tail goes live (the finished item has
    /// it all).
    pub(super) fn output_delta(&mut self, params: &Value) {
        let id = params["itemId"].as_str().unwrap_or_default().to_owned();
        let output = self.outputs.entry(id.clone()).or_default();

        output.push_str(params["delta"].as_str().unwrap_or_default());

        // Only the tail is ever sent: the rest is dropped once it outgrows the slack.
        if output.len() > LIVE_OUTPUT + SLACK {
            *output = tail(output, LIVE_OUTPUT).to_owned();
        }

        let content = text_content(tail(output, LIVE_OUTPUT));

        self.up(json!({"sessionUpdate": "tool_call_update", "toolCallId": id, "content": content}));
    }

    /// `item/started` (`completed` false) or `item/completed`.
    pub(super) fn item(&mut self, item: &Value, completed: bool) {
        let id = item["id"].as_str().unwrap_or_default().to_owned();
        let kind = if completed {
            "tool_call_update"
        } else {
            "tool_call"
        };

        match item["type"].as_str().unwrap_or_default() {
            "agentMessage" if completed && !self.streamed.contains(&id) => {
                self.up(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": item["text"]}}));
            }
            "commandExecution" => self.command(item, id, kind, completed),
            "fileChange" => self.up(file_change(item, id, kind)),
            "mcpToolCall" | "dynamicToolCall" => self.up(tool(item, id, kind, completed)),
            "webSearch" => {
                let status = if completed {
                    "completed"
                } else {
                    "in_progress"
                };

                let title = format!("Search {}", item["query"].as_str().unwrap_or_default());

                self.up(json!({"sessionUpdate": kind, "toolCallId": id, "title": title, "kind": "fetch", "status": status}));
            }
            _ => {}
        }
    }

    fn command(&mut self, item: &Value, id: String, kind: &str, completed: bool) {
        let command = display_command(item["command"].as_str().unwrap_or_default());
        let (title, action) = command_label(item, &command);
        let mut update = json!({
            "sessionUpdate": kind,
            "toolCallId": id,
            "title": title,
            "kind": action,
            "status": status(item),
            "rawInput": {"command": command},
        });

        if completed {
            let buffered = self.outputs.remove(&id);
            let output = item["aggregatedOutput"].as_str().map_or_else(
                || tail(buffered.as_deref().unwrap_or_default(), LIVE_OUTPUT).to_owned(),
                str::to_owned,
            );

            update["content"] = text_content(&output);
        }

        self.up(update);
    }
}

/// A `fileChange` item: kind `edit`, its diffs fenced.
fn file_change(item: &Value, id: String, kind: &str) -> Value {
    let changes = item["changes"].as_array().cloned().unwrap_or_default();
    let paths: Vec<&str> = changes
        .iter()
        .filter_map(|change| change["path"].as_str())
        .collect();

    let diffs: Vec<String> = changes
        .iter()
        .map(|change| {
            let diff = change["diff"].as_str().unwrap_or_default();

            format!("```diff\n{diff}\n```")
        })
        .collect();

    json!({
        "sessionUpdate": kind,
        "toolCallId": id,
        "title": format!("Edit {}", paths.join(", ")),
        "kind": "edit",
        "status": status(item),
        "content": text_content(&diffs.join("\n")),
    })
}

/// An MCP or dynamic tool call: `server: tool`, its input and output raw.
fn tool(item: &Value, id: String, kind: &str, completed: bool) -> Value {
    let server = item["server"]
        .as_str()
        .or_else(|| item["namespace"].as_str())
        .unwrap_or("tool");

    let failed = item["error"].is_object() || item["success"] == false;
    let status = match (completed, failed) {
        (false, _) => "in_progress",
        (true, true) => "failed",
        (true, false) => "completed",
    };

    let output = if item["error"].is_object() {
        &item["error"]
    } else {
        &item["result"]
    };

    json!({
        "sessionUpdate": kind,
        "toolCallId": id,
        "title": mcp_label(server, item["tool"].as_str().unwrap_or_default(), None),
        "kind": "other",
        "status": status,
        "rawInput": item["arguments"],
        "rawOutput": output,
        "_meta": {"dune": {"server": server.replace('_', " "), "tool": item["tool"]}},
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::AcpOut;

    struct Capture(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Capture {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);

            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_long_output_keeps_only_a_bounded_tail() {
        let written = Arc::new(Mutex::new(Vec::new()));
        let mut translate = Translate::new(AcpOut::new(Capture(Arc::clone(&written))), "s");
        let chunk = "y".repeat(1000);

        for _ in 0..200 {
            translate.output_delta(&json!({"itemId": "c1", "delta": chunk}));
        }

        assert!(translate.outputs["c1"].len() <= LIVE_OUTPUT + SLACK);

        translate.output_delta(&json!({"itemId": "c1", "delta": "the end"}));
        written.lock().unwrap().clear();
        translate.item(
            &json!({"type": "commandExecution", "id": "c1", "command": "yes", "status": "completed", "exitCode": 0}),
            true,
        );

        let line = String::from_utf8(written.lock().unwrap().clone()).unwrap();
        let message: Value = serde_json::from_str(line.trim()).unwrap();
        let text = message["params"]["update"]["content"][0]["content"]["text"]
            .as_str()
            .unwrap();

        assert_eq!(text.len(), LIVE_OUTPUT);
        assert!(text.ends_with("the end"));
        assert!(translate.outputs.is_empty());
    }

    #[test]
    fn the_live_tail_never_cuts_a_char() {
        assert_eq!(tail("aébc", 3), "bc");
        assert_eq!(tail("abc", 10), "abc");
    }

    #[test]
    fn a_file_change_is_an_edit_with_fenced_diffs() {
        let item = json!({"status": "completed", "changes": [
            {"path": "a.rs", "kind": {"type": "update"}, "diff": "-a\n+b"},
            {"path": "b.rs", "kind": {"type": "add"}, "diff": "+c"},
        ]});

        let update = file_change(&item, "fc_1".to_owned(), "tool_call_update");

        assert_eq!(update["title"], "Edit a.rs, b.rs");
        assert_eq!(update["kind"], "edit");
        assert_eq!(update["status"], "completed");
        assert_eq!(
            update["content"][0]["content"]["text"],
            "```diff\n-a\n+b\n```\n```diff\n+c\n```"
        );
    }

    #[test]
    fn an_mcp_call_is_titled_by_server_and_tool() {
        let item = json!({"server": "git_hub", "tool": "list_issues", "arguments": {"q": 1}, "error": {"message": "x"}});
        let update = tool(&item, "m1".to_owned(), "tool_call_update", true);

        assert_eq!(update["title"], "git hub: list issues");
        assert_eq!(update["status"], "failed");
        assert_eq!(update["rawOutput"], json!({"message": "x"}));
        assert_eq!(
            update["_meta"]["dune"],
            json!({"server": "git hub", "tool": "list_issues"})
        );
    }
}
