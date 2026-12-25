#![allow(dead_code)]

use dune_core::transcript::Transcript;
use dune_proto::model::transcript::SessionItem;
use serde_json::{Value, json};

pub fn update(body: Value) -> Value {
    json!({"sessionId": "s1", "update": body})
}

pub fn chunk(kind: &str, text: &str) -> Value {
    update(json!({"sessionUpdate": kind, "content": {"type": "text", "text": text}}))
}

pub fn tool_call(id: &str, kind: &str, status: &str) -> Value {
    update(json!({
        "sessionUpdate": "tool_call", "toolCallId": id, "title": format!("tool {id}"),
        "kind": kind, "status": status,
    }))
}

pub fn tool_update(id: &str, body: Value) -> Value {
    let mut update_body = json!({"sessionUpdate": "tool_call_update", "toolCallId": id});
    if let (Some(base), Some(extra)) = (update_body.as_object_mut(), body.as_object()) {
        base.extend(extra.clone());
    }

    update(update_body)
}

pub fn folded(updates: &[Value]) -> Transcript {
    let mut transcript = Transcript::default();
    for u in updates {
        transcript.apply(u);
    }

    transcript
}

pub fn agent_text(item: &SessionItem) -> Option<&str> {
    match item {
        SessionItem::Agent { text } => Some(text),
        _ => None,
    }
}
