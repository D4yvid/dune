//! The tools: a table of name, manual and schema, and the dispatch.

mod capped;
mod find;
mod read;
mod search;
mod sync;
mod walk;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::ToolContext;

pub use sync::run_with as work_sync_with;

struct Tool {
    name: &'static str,
    /// The full manual. Its first line is the description in `tools/list`.
    manual: &'static str,
    schema: fn() -> Value,
}

const TOOLS: [Tool; 5] = [
    Tool {
        name: "search",
        manual: include_str!("search.md"),
        schema: search::schema,
    },
    Tool {
        name: "find_files",
        manual: include_str!("find_files.md"),
        schema: find::schema,
    },
    Tool {
        name: "read_range",
        manual: include_str!("read_range.md"),
        schema: read::schema,
    },
    Tool {
        name: "work_sync",
        manual: include_str!("work_sync.md"),
        schema: sync::schema,
    },
    Tool {
        name: "env_build",
        manual: include_str!("env_build.md"),
        schema: || json!({"type": "object", "properties": {}}),
    },
];

/// The full manual of a tool, whose first line is its one-line description.
pub fn manual(name: &str) -> Option<&'static str> {
    TOOLS
        .iter()
        .find(|tool| tool.name == name)
        .map(|tool| tool.manual)
}

/// The `tools/list` entries.
pub fn list() -> Vec<Value> {
    TOOLS
        .iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.manual.lines().next().unwrap_or_default(),
                "inputSchema": (tool.schema)(),
            })
        })
        .collect()
}

/// Runs a tool. `None` means the tool does not exist; the `Err` text is a tool error.
pub fn call(name: &str, args: Value, ctx: &mut ToolContext) -> Option<Result<String, String>> {
    Some(match name {
        "search" => parse(args).and_then(|args| search::run(&ctx.root, &args)),
        "find_files" => parse(args).and_then(|args| find::run(&ctx.root, &args)),
        "read_range" => parse(args).and_then(|args| read::run(&ctx.root, &args)),
        "work_sync" => sync::run(&ctx.root, ctx.base.as_deref()),
        "env_build" => env_build(args, ctx),
        _ => return None,
    })
}

fn parse<T: DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|err| format!("invalid arguments: {err}"))
}

fn env_build(args: Value, ctx: &mut ToolContext) -> Result<String, String> {
    match ctx.bridge.as_mut() {
        Some(bridge) => bridge.call("env_build", args),
        None => Err(
            "this session has no usable connection to the daemon (see the server log)".to_owned(),
        ),
    }
}
