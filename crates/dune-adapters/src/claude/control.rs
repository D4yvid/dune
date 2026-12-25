// Adapted from moe (crates/moe-adapters/src/claude.rs), AGPL-3.0-only.
//! Lines to `claude`'s stdin, its control requests, and the permission flow for `can_use_tool`.

use std::io::Write;
use std::process::ChildStdin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::Claude;
use super::tools::{tool_kind, tool_title};
use super::translate::Translate;
use crate::{locked, permission_options};

const REJECTED: &str = "The user rejected this action in dune.";
const UNANSWERED: &str = "The user did not answer in dune.";

pub(super) fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);

    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Writes one line; a failure is only logged (the reader thread sees the exit).
pub(super) fn write_line(stdin: &Mutex<ChildStdin>, line: &Value) {
    if let Err(error) = try_write_line(stdin, line) {
        tracing::warn!(%error, "write to claude failed");
    }
}

pub(super) fn try_write_line(stdin: &Mutex<ChildStdin>, line: &Value) -> std::io::Result<()> {
    let mut stdin = locked(stdin);

    writeln!(stdin, "{line}").and_then(|()| stdin.flush())
}

/// A `control_request` with a fresh id `dune-<kind>-<n>`.
pub(super) fn control_request(kind: &str, request: Value) -> Value {
    json!({
        "type": "control_request",
        "request_id": format!("dune-{kind}-{}", next_id()),
        "request": request,
    })
}

/// Stops the turn; `cancel_queued` drops unread steers too, so no turn starts after Stop.
pub(super) fn interrupt_request() -> Value {
    control_request(
        "int",
        json!({"subtype": "interrupt", "cancel_queued": true}),
    )
}

/// Moves every foreground Bash to the background (the terminal UI's Ctrl+B): the command goes on
/// running and a steer is read at once. A CLI without it answers `unsupported_request`.
pub(super) fn background_request() -> Value {
    control_request("bg", json!({"subtype": "background_tasks"}))
}

fn control_response(request_id: &Value, response: Value) -> Value {
    json!({
        "type": "control_response",
        "response": {"subtype": "success", "request_id": request_id, "response": response},
    })
}

impl Translate {
    /// A `control_request` from `claude`: `can_use_tool` asks the client, anything else is refused.
    pub(super) fn control(&self, me: &Arc<Claude>, message: &Value) {
        let request_id = message["request_id"].clone();
        let request = &message["request"];

        if request["subtype"] != "can_use_tool" {
            tracing::debug!(subtype = %request["subtype"], "claude control request refused");
            write_line(
                &me.stdin,
                &json!({"type": "control_response", "response": {
                    "subtype": "error", "request_id": request_id, "error": "not supported by dune",
                }}),
            );

            return;
        }

        let name = request["tool_name"].as_str().unwrap_or_default().to_owned();
        let input = request["input"].clone();
        // AskUserQuestion is answered, never allowed blindly: "always" would hand Claude empty
        // answers.
        let ask = name == "AskUserQuestion";
        let mut tool_call = json!({
            "toolCallId": request["tool_use_id"].as_str().unwrap_or(&name),
            "title": tool_title(&name, &input, None),
            "kind": tool_kind(&name),
            "rawInput": input,
        });

        let options = if ask {
            tool_call["_meta"] = json!({"dune": {"questions": input["questions"]}});
            json!([
                {"optionId": "allow", "name": "Answer", "kind": "allow_once"},
                {"optionId": "reject", "name": "Skip", "kind": "reject_once"},
            ])
        } else {
            tool_call["_meta"] = json!({"dune": {"tool": name}});
            self.mark_always(&name, &mut tool_call);
            permission_options()
        };

        let weak = Arc::downgrade(me);
        let always = Arc::clone(&self.always);

        self.acp
            .ask_permission(&self.session, tool_call, options, move |chosen, result| {
                let Some(me) = weak.upgrade() else {
                    return;
                };

                let answers = &result["_meta"]["dune"]["answers"];
                let response = decide(chosen.as_deref(), ask, input, answers, &always, &name);

                tracing::info!(tool = %name, ?chosen, "permission decided");
                write_line(&me.stdin, &control_response(&request_id, response));
            });
    }

    /// Tools the user allowed "always" this session are flagged for the client to apply.
    fn mark_always(&self, name: &str, tool_call: &mut Value) {
        if locked(&self.always).contains(name) {
            tool_call["_meta"]["dune"]["sessionAlways"] = json!(true);
        }
    }
}

/// The `can_use_tool` answer for the option the client chose.
fn decide(
    chosen: Option<&str>,
    ask: bool,
    input: Value,
    answers: &Value,
    always: &Mutex<std::collections::HashSet<String>>,
    name: &str,
) -> Value {
    match chosen {
        Some("allow") if ask => ask_answer(input, answers),
        Some("allow") => json!({"behavior": "allow", "updatedInput": input}),
        Some("always") => {
            locked(always).insert(name.to_owned());
            json!({"behavior": "allow", "updatedInput": input})
        }
        _ => json!({"behavior": "deny", "message": REJECTED}),
    }
}

/// `AskUserQuestion`'s answer: the input plus the user's answers, or a deny when none came.
fn ask_answer(input: Value, answers: &Value) -> Value {
    if !answers.is_object() {
        return json!({"behavior": "deny", "message": UNANSWERED});
    }

    let mut updated = input;

    updated["answers"] = answers.clone();

    json!({"behavior": "allow", "updatedInput": updated})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ask_user_question_carries_answers() {
        let input = json!({"questions": [{"question": "Q?"}]});
        let answer = ask_answer(input.clone(), &json!({"Q?": "yes"}));

        assert_eq!(answer["behavior"], "allow");
        assert_eq!(answer["updatedInput"]["answers"]["Q?"], "yes");
        assert_eq!(answer["updatedInput"]["questions"][0]["question"], "Q?");
        assert_eq!(ask_answer(input, &Value::Null)["behavior"], "deny");
    }

    #[test]
    fn always_is_remembered_and_anything_else_denies() {
        let always = Mutex::new(std::collections::HashSet::new());
        let input = json!({"command": "ls"});

        let allowed = decide(
            Some("always"),
            false,
            input.clone(),
            &Value::Null,
            &always,
            "Bash",
        );

        let denied = decide(None, false, input, &Value::Null, &always, "Bash");

        assert_eq!(allowed["behavior"], "allow");
        assert!(locked(&always).contains("Bash"));
        assert_eq!(denied, json!({"behavior": "deny", "message": REJECTED}));
    }
}
