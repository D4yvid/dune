//! JSON-RPC 2.0 for MCP: `initialize`, `ping`, `tools/list` and `tools/call`.

use serde_json::{Value, json};

use crate::ToolContext;
use crate::tools;

const PROTOCOL_VERSION: &str = "2025-06-18";
pub const PARSE_ERROR: i64 = -32700;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_REQUEST: i64 = -32600;
const INVALID_PARAMS: i64 = -32602;

/// Answers one request line, or returns `None` for a notification.
pub fn handle_line(line: &str, ctx: &mut ToolContext) -> Option<Value> {
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Some(error(&Value::Null, PARSE_ERROR, "parse error"));
    };

    if !message.is_object() {
        return Some(error(&Value::Null, INVALID_REQUEST, "invalid request"));
    }

    let id = message.get("id")?.clone();
    let method = message.get("method").and_then(Value::as_str).unwrap_or("");
    let params = message.get("params").unwrap_or(&Value::Null);

    Some(match dispatch(method, params, ctx) {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err((code, message)) => error(&id, code, &message),
    })
}

fn dispatch(method: &str, params: &Value, ctx: &mut ToolContext) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "dune", "version": env!("CARGO_PKG_VERSION")},
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools::list()})),
        "tools/call" => call(params, ctx),
        _ => Err((METHOD_NOT_FOUND, format!("method not found: {method}"))),
    }
}

fn call(params: &Value, ctx: &mut ToolContext) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((INVALID_PARAMS, "missing tool name".to_owned()))?;

    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let outcome = tools::call(name, args, ctx)
        .ok_or_else(|| (INVALID_PARAMS, format!("unknown tool: {name}")))?;

    let (text, is_error) = match outcome {
        Ok(text) => (text, false),
        Err(text) => (text, true),
    };

    Ok(json!({"content": [{"type": "text", "text": text}], "isError": is_error}))
}

pub fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}
