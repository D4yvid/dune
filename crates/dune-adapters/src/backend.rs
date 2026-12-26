// Adapted from moe (crates/moe-adapters/src/lib.rs), AGPL-3.0-only.
//! The seam between the ACP frame and an engine.

use serde_json::Value;

use crate::mcp_config::{self, McpServer};

/// Called once when a request ends: the ACP result, or an error message.
pub type Done = Box<dyn FnOnce(Result<Value, String>) + Send>;

/// One running agent conversation behind an ACP session.
pub trait Backend: Send + Sync {
    /// `choice` is dune's pick for this turn (`_meta.dune`).
    fn prompt(&self, blocks: &[Value], choice: &Choice, done: Done);

    fn cancel(&self);

    /// Models this agent offers, as ACP `SessionModelState`-like JSON.
    fn models(&self) -> Value;

    /// A message that joins the running turn (`_dune/steer`). `reply` gets an error when there
    /// is no turn to join or the agent cannot steer, and the caller queues the message.
    fn steer(&self, _blocks: &[Value], _message_index: Option<u64>, reply: Done) {
        reply(Err("this agent can't steer a running turn".to_owned()));
    }
}

/// What dune picked for a session or a turn, from `params._meta.dune`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub model: Option<String>,
    /// Resume this agent session (the token an earlier `resume_token` announced).
    pub resume: Option<String>,
    /// Claude permission mode: default, acceptEdits, plan, bypassPermissions.
    pub permission_mode: Option<String>,
    /// Instructions the agent gets from the harness, sent at `session/new`.
    pub instructions: Option<String>,
    /// The stdio MCP servers of `session/new` `mcpServers`; empty on a prompt.
    pub mcp_servers: Vec<McpServer>,
}

impl Choice {
    /// `"default"` means "no choice" for the model only: it is a real Claude permission mode.
    pub fn from_meta(params: &Value) -> Self {
        let meta = &params["_meta"]["dune"];
        let text = |key: &str| {
            meta[key]
                .as_str()
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };

        Self {
            model: text("model").filter(|model| model != "default"),
            resume: text("resume"),
            permission_mode: text("permission_mode"),
            instructions: text("instructions"),
            mcp_servers: mcp_config::from_params(params),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use serde_json::json;

    use super::*;

    struct Stub;

    impl Backend for Stub {
        fn prompt(&self, _blocks: &[Value], _choice: &Choice, _done: Done) {}

        fn cancel(&self) {}

        fn models(&self) -> Value {
            json!({})
        }
    }

    #[test]
    fn the_default_steer_refuses_with_a_fixed_message() {
        let seen = Arc::new(Mutex::new(None));
        let sink = Arc::clone(&seen);

        Stub.steer(
            &[],
            None,
            Box::new(move |result| *sink.lock().unwrap() = Some(result)),
        );

        assert_eq!(
            seen.lock().unwrap().take(),
            Some(Err("this agent can't steer a running turn".to_owned()))
        );
    }

    #[test]
    fn choice_reads_meta_dune_and_ignores_defaults() {
        let params = json!({"_meta": {"dune": {
            "model": "default", "resume": "r1", "permission_mode": "plan", "instructions": "be brief",
        }}});

        let choice = Choice::from_meta(&params);

        assert_eq!(choice.model, None);
        assert_eq!(choice.resume.as_deref(), Some("r1"));
        assert_eq!(choice.permission_mode.as_deref(), Some("plan"));
        assert_eq!(choice.instructions.as_deref(), Some("be brief"));
        assert_eq!(Choice::from_meta(&json!({})), Choice::default());
    }

    #[test]
    fn default_is_a_permission_mode_and_only_the_model_sentinel() {
        let params = json!({"_meta": {"dune": {"model": "default", "permission_mode": "default"}}});

        let choice = Choice::from_meta(&params);

        assert_eq!(choice.model, None);
        assert_eq!(choice.permission_mode.as_deref(), Some("default"));
    }
}
