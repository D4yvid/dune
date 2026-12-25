// Adapted from moe (crates/moe-adapters/src/codex.rs), AGPL-3.0-only.
//! Requests from the app-server: approvals become `session/request_permission`.
//!
//! Threads run with `approvalPolicy: "never"`, so none are expected; one that comes anyway is
//! asked, never approved blindly. MCP tool approvals arrive as an empty elicitation form and
//! are accepted unless Codex says the user must answer.

use std::sync::Arc;

use serde_json::{Value, json};

use super::Codex;
use super::command::display_command;
use super::translate::Translate;
use crate::permission_options;

const METHOD_NOT_FOUND: i64 = -32601;

/// The decision for a command or file change, from the option the client chose.
fn decision(chosen: Option<&str>) -> &'static str {
    match chosen {
        Some("allow") => "accept",
        Some("always") => "acceptForSession",
        _ => "decline",
    }
}

/// The tool call a command or file-change approval asks about.
fn approval_tool_call(method: &str, params: &Value) -> Value {
    if method == "item/commandExecution/requestApproval" {
        let command = display_command(params["command"].as_str().unwrap_or("command"));

        return json!({
            "toolCallId": params["itemId"],
            "title": command,
            "kind": "execute",
            "rawInput": {"command": command},
            "_meta": {"dune": {"tool": "Bash"}},
        });
    }

    json!({
        "toolCallId": params["itemId"],
        "title": params["reason"].as_str().unwrap_or("Apply file changes"),
        "kind": "edit",
        "rawInput": {"command": params["command"]},
        "_meta": {"dune": {"tool": "Edit"}},
    })
}

/// An MCP tool approval: an empty form Codex marks `mcp_tool_call`. The tool call, the options
/// and whether "always" lasts the session; `None` for a form that asks for data.
fn mcp_approval(params: &Value, id: &Value) -> Option<(Value, Value, bool)> {
    let schema = &params["requestedSchema"];
    let meta = &params["_meta"];
    let empty_form = matches!(
        params["mode"].as_str(),
        Some("form" | "openai/form" | "openaiForm")
    ) && schema["type"] == "object"
        && schema["properties"].as_object()?.is_empty()
        && schema["required"].as_array().is_none_or(Vec::is_empty);

    if !empty_form || meta["codex_approval_kind"] != "mcp_tool_call" {
        return None;
    }

    let server = params["serverName"].as_str()?;
    let name = meta["tool_name"].as_str()?;
    let persist = &meta["persist"];
    let session = persist == "session"
        || persist
            .as_array()
            .is_some_and(|kinds| kinds.iter().any(|kind| kind == "session"));

    let mut options = permission_options();

    if !session && let Some(options) = options.as_array_mut() {
        options.retain(|option| option["optionId"] != "always");
    }

    let tool_call = json!({
        "toolCallId": format!("mcp-approval-{id}"),
        "title": params["message"].as_str().unwrap_or(name),
        "kind": "other",
        "rawInput": meta["tool_params"],
        "_meta": {"dune": {"tool": format!("mcp__{server}__{name}"), "server": server}},
    });

    Some((tool_call, options, session))
}

fn mcp_response(chosen: Option<&str>, session: bool) -> Value {
    let action = match chosen {
        Some("allow" | "always") => "accept",
        Some("reject") => "decline",
        _ => "cancel",
    };

    let meta = (session && chosen == Some("always")).then(|| json!({"persist": "session"}));

    json!({"action": action, "content": null, "_meta": meta})
}

/// Codex asks the user itself only when it says so: the thread approves on its own otherwise.
fn needs_user(params: &Value) -> bool {
    let meta = &params["_meta"];

    meta["codex_strict_auto_review"] == true || meta["codex_requires_user_input"] == true
}

impl Translate {
    pub(super) fn server_request(&self, me: &Arc<Codex>, method: &str, id: &Value, params: &Value) {
        match method {
            "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => {
                let tool_call = approval_tool_call(method, params);

                self.ask(me, id, tool_call, permission_options(), |chosen| {
                    let decision = decision(chosen);

                    tracing::info!(decision, "codex approval answered");

                    json!({"decision": decision})
                });
            }
            "mcpServer/elicitation/request" => self.elicitation(me, id, params),
            other => {
                tracing::warn!(method = other, "codex request not supported");
                me.rpc.respond_error(
                    id,
                    METHOD_NOT_FOUND,
                    &format!("dune does not handle {other}"),
                );
            }
        }
    }

    fn elicitation(&self, me: &Arc<Codex>, id: &Value, params: &Value) {
        let Some((tool_call, options, session)) = mcp_approval(params, id) else {
            tracing::warn!("codex MCP elicitation asks for a form dune cannot show; cancelled");
            me.rpc.respond(id, mcp_response(None, false));

            return;
        };

        if !needs_user(params) {
            me.rpc.respond(id, mcp_response(Some("allow"), false));

            return;
        }

        self.ask(me, id, tool_call, options, move |chosen| {
            mcp_response(chosen, session)
        });
    }

    /// Asks the client; the answer, made by `answer` from the chosen option, goes back to
    /// Codex's request `id`.
    fn ask(
        &self,
        me: &Arc<Codex>,
        id: &Value,
        tool_call: Value,
        options: Value,
        answer: impl FnOnce(Option<&str>) -> Value + Send + 'static,
    ) {
        let weak = Arc::downgrade(me);
        let id = id.clone();

        self.acp
            .ask_permission(&self.session, tool_call, options, move |chosen, _| {
                if let Some(me) = weak.upgrade() {
                    me.rpc.respond(&id, answer(chosen.as_deref()));
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mcp_form() -> Value {
        json!({
            "mode": "form",
            "serverName": "docs",
            "message": "Allow search?",
            "_meta": {"codex_approval_kind": "mcp_tool_call", "tool_name": "search", "tool_params": {}, "persist": ["session", "always"]},
            "requestedSchema": {"type": "object", "properties": {}},
        })
    }

    #[test]
    fn decisions_map_allow_always_and_anything_else() {
        assert_eq!(decision(Some("allow")), "accept");
        assert_eq!(decision(Some("always")), "acceptForSession");
        assert_eq!(decision(Some("reject")), "decline");
        assert_eq!(decision(None), "decline");
    }

    #[test]
    fn a_file_change_approval_is_an_edit() {
        let call = approval_tool_call(
            "item/fileChange/requestApproval",
            &json!({"itemId": "fc_1", "reason": "Write the config"}),
        );

        assert_eq!(call["kind"], "edit");
        assert_eq!(call["title"], "Write the config");
        assert_eq!(call["_meta"]["dune"]["tool"], "Edit");
    }

    #[test]
    fn mcp_tool_approvals_are_routed_without_approving_arbitrary_forms() {
        let (call, options, session) = mcp_approval(&mcp_form(), &json!(42)).unwrap();

        assert_eq!(call["_meta"]["dune"]["tool"], "mcp__docs__search");
        assert_eq!(call["toolCallId"], "mcp-approval-42");
        assert!(
            options
                .as_array()
                .unwrap()
                .iter()
                .any(|option| option["optionId"] == "always")
        );
        assert_eq!(
            mcp_response(Some("always"), session),
            json!({"action": "accept", "content": null, "_meta": {"persist": "session"}})
        );
        assert_eq!(mcp_response(Some("reject"), session)["action"], "decline");
        assert_eq!(mcp_response(None, session)["action"], "cancel");

        let mut form = mcp_form();

        form["requestedSchema"]["properties"] = json!({"password": {"type": "string"}});
        assert!(mcp_approval(&form, &json!(42)).is_none());

        let mut other = mcp_form();

        other["_meta"]["codex_approval_kind"] = json!("browser_auth");
        assert!(mcp_approval(&other, &json!(42)).is_none());
        assert!(!needs_user(&mcp_form()));

        let mut strict = mcp_form();

        strict["_meta"]["codex_requires_user_input"] = json!(true);
        assert!(needs_user(&strict));
    }
}
