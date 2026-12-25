// Adapted from moe (crates/moe-adapters/src/claude.rs), AGPL-3.0-only.
//! `claude`'s stdout, one stream-json message at a time, as ACP updates.

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::process::ChildStdout;
use std::sync::{Arc, Mutex, Weak};

use serde_json::{Value, json};

use super::Claude;
use crate::{AcpOut, locked};

pub(super) struct Translate {
    pub(super) acp: AcpOut,
    pub(super) session: String,
    /// Tools the user allowed for the whole session.
    pub(super) always: Arc<Mutex<HashSet<String>>>,
    /// Text came as stream deltas this message, so the final assistant message must not repeat it.
    pub(super) streamed_text: bool,
    /// Thinking came as deltas this message; otherwise it comes whole in the assistant message.
    pub(super) streamed_thinking: bool,
    /// Context tokens of the most recent single API request (not cumulative across tool calls).
    pub(super) last_context: u64,
}

impl Translate {
    pub(super) fn new(acp: AcpOut, session: &str) -> Self {
        Self {
            acp,
            session: session.to_owned(),
            always: Arc::new(Mutex::new(HashSet::new())),
            streamed_text: false,
            streamed_thinking: false,
            last_context: 0,
        }
    }

    pub(super) fn up(&self, update: Value) {
        self.acp.update(&self.session, update);
    }

    pub(super) fn on(&mut self, me: &Arc<Claude>, message: &Value) {
        // A subagent's messages stay out of the main conversation.
        if message["parent_tool_use_id"].is_string() {
            return;
        }

        match message["type"].as_str().unwrap_or_default() {
            "system" => self.system(me, message),
            "rate_limit_event" => self.rate_limit(message),
            "stream_event" => self.stream_event(&message["event"]),
            "assistant" => self.assistant(message),
            "user" => self.user(me, message),
            "result" => self.result(me, message),
            "control_request" => self.control(me, message),
            other => tracing::debug!(kind = other, "claude message ignored"),
        }
    }

    fn system(&mut self, me: &Claude, message: &Value) {
        locked(&me.turn).track_shell(message);

        match message["subtype"].as_str() {
            Some("init") => self.init(message),
            Some("status") if message["status"] == "compacting" => {
                self.up(json!({"sessionUpdate": "compaction", "status": "in_progress"}));
            }
            Some("compact_boundary") => {
                let meta = &message["compact_metadata"];

                self.last_context = 0;
                self.up(json!({
                    "sessionUpdate": "compaction",
                    "status": "completed",
                    "preTokens": meta["pre_tokens"],
                    "postTokens": meta["post_tokens"],
                }));
            }
            _ => tracing::debug!(subtype = %message["subtype"], "claude system message ignored"),
        }
    }

    /// The commands the session offers, and its id: the resume token.
    fn init(&self, message: &Value) {
        let commands: Vec<Value> = message["slash_commands"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|name| json!({"name": name, "description": ""}))
            .collect();

        tracing::info!(model = %message["model"], "claude session init");
        self.up(
            json!({"sessionUpdate": "available_commands_update", "availableCommands": commands}),
        );

        if let Some(id) = message["session_id"].as_str() {
            self.acp.resume_token(&self.session, id);
        }
    }

    fn rate_limit(&self, message: &Value) {
        let info = &message["rate_limit_info"];

        if info.is_object() {
            self.up(json!({"sessionUpdate": "session_info_update", "_meta": {"dune": {"rateLimit": info}}}));
        }
    }

    /// The echo of a steer (it joined the turn), and tool results.
    fn user(&self, me: &Claude, message: &Value) {
        if let Some(uuid) = message["uuid"].as_str() {
            self.steer_taken(me, uuid);
        }

        let blocks = message["message"]["content"]
            .as_array()
            .into_iter()
            .flatten();

        for block in blocks.filter(|block| block["type"] == "tool_result") {
            self.up(super::tools::tool_result(block));
        }
    }

    fn steer_taken(&self, me: &Claude, uuid: &str) {
        let taken = {
            let mut turn = locked(&me.turn);
            let taken = turn.steers.remove(uuid);

            // The steer started another turn: the prompt ends with that turn's result.
            if taken.is_some() {
                turn.result = None;
            }

            taken
        };

        let Some(index) = taken else {
            return;
        };

        tracing::info!(uuid, "claude took the steer in");

        if let Some(index) = index {
            self.up(json!({"sessionUpdate": "_dune_steer_taken", "messageIndex": index}));
        }
    }
}

/// What the reader does when `claude`'s stdout closes.
pub(super) type OnEnd = Box<dyn FnOnce() + Send>;

/// Reads `claude`'s stdout on its own thread until it closes, then runs `on_end`.
pub(super) fn read(
    stdout: ChildStdout,
    claude: Weak<Claude>,
    mut translate: Translate,
    on_end: OnEnd,
) -> std::io::Result<()> {
    let reader = move || {
        let mut input = BufReader::new(stdout);
        let mut raw = Vec::new();

        loop {
            raw.clear();

            if !matches!(input.read_until(b'\n', &mut raw), Ok(read) if read > 0) {
                break;
            }

            let Some(me) = claude.upgrade() else {
                break;
            };

            match serde_json::from_slice::<Value>(&raw) {
                Ok(message) => translate.on(&me, &message),
                Err(_) => tracing::debug!("non-JSON line from claude"),
            }
        }

        on_end();
    };

    std::thread::Builder::new()
        .name("dune-claude-read".to_owned())
        .spawn(reader)
        .map(drop)
}
