// Adapted from moe (crates/moe-core/src/transcript/tools.rs), AGPL-3.0-only.

use dune_proto::model::channel::ToolStatus;
use dune_proto::model::transcript::{Diff, SessionItem, ToolKind};
use serde_json::Value;

use super::apply::block_text;
use super::{Changes, Transcript};

const OUTPUT_CAP: usize = 16 * 1024;

fn tool_kind(raw: &str) -> ToolKind {
    match raw {
        "read" => ToolKind::Read,
        "edit" => ToolKind::Edit,
        "delete" => ToolKind::Delete,
        "move" => ToolKind::Move,
        "search" => ToolKind::Search,
        "execute" => ToolKind::Execute,
        "think" => ToolKind::Think,
        "fetch" => ToolKind::Fetch,
        _ => ToolKind::Other,
    }
}

fn tool_status(raw: &str) -> ToolStatus {
    match raw {
        "completed" => ToolStatus::Done,
        "failed" => ToolStatus::Failed,
        _ => ToolStatus::Running,
    }
}

/// The command of a tool input; Antigravity names it `CommandLine`.
pub(super) fn command_of(raw: &Value) -> Option<String> {
    let command = if raw["command"].is_null() {
        &raw["CommandLine"]
    } else {
        &raw["command"]
    };

    match command {
        Value::String(s) => Some(s.clone()),
        Value::Array(a) => Some(
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" "),
        ),
        _ => None,
    }
}

/// Keeps the last 16 KiB of `text`, cutting on a char boundary.
fn cap_output(text: &str) -> String {
    let mut start = text.len().saturating_sub(OUTPUT_CAP);
    while !text.is_char_boundary(start) {
        start += 1;
    }

    text[start..].to_string()
}

fn content_blocks(content: &[Value]) -> (String, Vec<Diff>) {
    let mut output = String::new();
    let mut diffs = Vec::new();
    for block in content {
        match block["type"].as_str() {
            Some("content") => {
                if let Some(text) = block_text(&block["content"]) {
                    output.push_str(&text);
                    output.push('\n');
                }
            }
            Some("diff") => diffs.push(Diff {
                path: block["path"].as_str().unwrap_or_default().to_string(),
                old_text: block["oldText"].as_str().map(str::to_string),
                new_text: block["newText"].as_str().unwrap_or_default().to_string(),
            }),
            _ => {}
        }
    }

    (output.trim_end().to_string(), diffs)
}

fn raw_output(raw: &Value) -> Option<String> {
    match raw {
        Value::String(s) => Some(s.clone()),
        Value::Object(o) => o
            .get("output")
            .or_else(|| o.get("stdout"))
            .and_then(Value::as_str)
            .map(str::to_string),
        _ => None,
    }
}

/// Output and diffs an update carries: the `content` blocks win over `rawOutput`.
fn tool_payload(u: &Value) -> (Option<String>, Option<Vec<Diff>>) {
    let blocks = u["content"]
        .as_array()
        .map(|content| content_blocks(content));
    let (output, diffs) = match blocks {
        Some((output, diffs)) => (
            Some(output).filter(|o| !o.is_empty()),
            Some(diffs).filter(|d| !d.is_empty()),
        ),
        None => (None, None),
    };

    (
        output
            .or_else(|| raw_output(&u["rawOutput"]))
            .map(|o| cap_output(&o)),
        diffs,
    )
}

impl Transcript {
    fn tool_index(&self, id: &str) -> Option<usize> {
        self.items
            .iter()
            .rposition(|i| matches!(i, SessionItem::Tool { id: tool_id, .. } if tool_id == id))
    }

    pub(super) fn tool_call(&mut self, u: &Value) -> Changes {
        // Some adapters re-send tool_call for an id they already announced:
        // merge, so what the re-send omits (output, diffs) is kept.
        let known = u["toolCallId"].as_str().and_then(|id| self.tool_index(id));
        if known.is_some() {
            return self.tool_call_update(u);
        }
        let (output, diffs) = tool_payload(u);

        self.push(SessionItem::Tool {
            id: u["toolCallId"].as_str().unwrap_or_default().to_string(),
            title: u["title"].as_str().unwrap_or_default().to_string(),
            tool_kind: tool_kind(u["kind"].as_str().unwrap_or("other")),
            status: tool_status(u["status"].as_str().unwrap_or("pending")),
            command: command_of(&u["rawInput"]),
            output,
            diffs: diffs.unwrap_or_default(),
        })
    }

    pub(super) fn tool_call_update(&mut self, u: &Value) -> Changes {
        let Some(index) = u["toolCallId"].as_str().and_then(|id| self.tool_index(id)) else {
            return Vec::new();
        };
        let (new_output, new_diffs) = tool_payload(u);
        if let SessionItem::Tool {
            title,
            tool_kind: kind,
            status,
            command,
            output,
            diffs,
            ..
        } = &mut self.items[index]
        {
            if let Some(s) = u["title"].as_str() {
                *title = s.to_string();
            }
            if let Some(s) = u["kind"].as_str() {
                *kind = self::tool_kind(s);
            }
            if let Some(s) = u["status"].as_str() {
                *status = tool_status(s);
            }
            if let Some(c) = command_of(&u["rawInput"]) {
                *command = Some(c);
            }
            if new_output.is_some() {
                *output = new_output;
            }
            if let Some(d) = new_diffs {
                *diffs = d;
            }
        }

        vec![index]
    }
}
