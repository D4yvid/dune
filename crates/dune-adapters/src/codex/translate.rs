// Adapted from moe (crates/moe-adapters/src/codex.rs), AGPL-3.0-only.
//! `codex app-server`'s stdout, one JSON-RPC message at a time: answers to our requests, its
//! own requests (approvals), and notifications as ACP updates.

use std::collections::{HashMap, HashSet};
use std::process::ChildStdout;
use std::sync::{Arc, Weak};

use serde_json::{Value, json};

use super::Codex;
use super::items::plan;
use crate::lines::{Incoming, oversized_notice, read_lines};
use crate::{AcpOut, locked};

pub(super) struct Translate {
    pub(super) acp: AcpOut,
    pub(super) session: String,
    /// Streamed command output by item id.
    pub(super) outputs: HashMap<String, String>,
    /// Agent messages that came as deltas: their completed item must not repeat the text.
    pub(super) streamed: HashSet<String>,
    /// Input and output tokens of the last model request.
    usage: (u64, u64),
    /// The errors this turn already showed: its failure does not repeat one.
    shown_errors: HashSet<String>,
}

impl Translate {
    pub(super) fn new(acp: AcpOut, session: &str) -> Self {
        Self {
            acp,
            session: session.to_owned(),
            outputs: HashMap::new(),
            streamed: HashSet::new(),
            usage: (0, 0),
            shown_errors: HashSet::new(),
        }
    }

    pub(super) fn up(&self, update: Value) {
        self.acp.update(&self.session, update);
    }

    fn chunk(&self, kind: &str, text: &Value) {
        self.up(json!({"sessionUpdate": kind, "content": {"type": "text", "text": text}}));
    }

    pub(super) fn on(&mut self, me: &Arc<Codex>, message: &Value) {
        let params = &message["params"];

        match (message["method"].as_str(), message.get("id")) {
            (None, Some(_)) => me.rpc.resolve(message),
            (Some(method), Some(id)) => self.server_request(me, method, id, params),
            (Some(method), None) => self.notification(me, method, params),
            (None, None) => tracing::debug!("a codex message without a method or an id"),
        }
    }

    fn notification(&mut self, me: &Codex, method: &str, params: &Value) {
        match method {
            "turn/started" => {
                if let Some(id) = params["turn"]["id"].as_str() {
                    me.turn_started(id);
                }
            }
            "item/agentMessage/delta" => {
                let item = params["itemId"].as_str().unwrap_or_default();

                self.streamed.insert(item.to_owned());
                self.chunk("agent_message_chunk", &params["delta"]);
            }
            "item/reasoning/summaryTextDelta" | "item/reasoning/textDelta" => {
                self.chunk("agent_thought_chunk", &params["delta"]);
            }
            "item/commandExecution/outputDelta" => self.output_delta(params),
            "item/started" => self.item(&params["item"], false),
            "item/completed" => self.item(&params["item"], true),
            "turn/plan/updated" => self.up(plan(params)),
            "thread/tokenUsage/updated" => self.token_usage(&params["tokenUsage"]),
            "account/rateLimits/updated" => self.up(json!({
                "sessionUpdate": "session_info_update",
                "_meta": {"dune": {"codexRateLimits": params["rateLimits"]}},
            })),
            "thread/name/updated" => self.renamed(params),
            "turn/completed" => self.completed(me, &params["turn"]),
            "error" => self.error(params),
            other => tracing::trace!(method = other, "codex notification ignored"),
        }
    }

    fn token_usage(&mut self, usage: &Value) {
        let last = &usage["last"];
        let input = last["inputTokens"].as_u64().unwrap_or(0);
        let output = last["outputTokens"].as_u64().unwrap_or(0);
        let size = usage["modelContextWindow"].as_u64().unwrap_or(0);

        self.usage = (input, output);
        self.up(json!({"sessionUpdate": "usage_update", "used": input + output, "size": size}));
    }

    fn renamed(&self, params: &Value) {
        let name = params["name"]
            .as_str()
            .or_else(|| params["threadName"].as_str());

        if let Some(name) = name {
            self.up(json!({"sessionUpdate": "session_info_update", "title": name}));
        }
    }

    /// `turn/completed`: the prompt response, `cancelled` when it was stopped.
    fn completed(&mut self, me: &Codex, turn: &Value) {
        let status = turn["status"].as_str().unwrap_or("completed");
        let finished = locked(&me.turn).complete(turn["id"].as_str());
        let cancelled = finished.as_ref().is_some_and(|(_, cancelled)| *cancelled);

        let message = turn["error"]["message"].as_str().unwrap_or("turn failed");

        if status == "failed" && !cancelled && !self.shown_errors.contains(message) {
            self.chunk(
                "agent_message_chunk",
                &json!(format!("\n\n**Error:** {message}")),
            );
        }

        self.streamed.clear();
        self.shown_errors.clear();

        let Some((done, cancelled)) = finished else {
            tracing::debug!(status, "a codex turn ended with no prompt waiting");

            return;
        };

        let stop = if cancelled || status == "interrupted" {
            "cancelled"
        } else {
            "end_turn"
        };

        let (input, output) = self.usage;

        tracing::info!(status, stop, "codex turn completed");
        done(Ok(json!({
            "stopReason": stop,
            "usage": {"inputTokens": input, "outputTokens": output, "totalTokens": input + output},
        })));
    }

    /// An `error` notification: shown once, unless Codex retries on its own.
    fn error(&mut self, params: &Value) {
        let message = params["error"]["message"]
            .as_str()
            .or_else(|| params["message"].as_str())
            .unwrap_or("error");

        if params["willRetry"] == true {
            tracing::debug!(%message, "codex error, retried by codex");

            return;
        }

        tracing::warn!(%message, "codex error notification");
        self.shown_errors.insert(message.to_owned());
        self.chunk(
            "agent_message_chunk",
            &json!(format!("\n\n**Codex:** {message}\n")),
        );
    }
}

/// What the reader does when `codex`'s stdout closes.
pub(super) type OnEnd = Box<dyn FnOnce() + Send>;

/// Reads `codex`'s stdout on its own thread until it closes, then runs `on_end`.
pub(super) fn read(
    stdout: ChildStdout,
    codex: Weak<Codex>,
    mut translate: Translate,
    on_end: OnEnd,
) -> std::io::Result<()> {
    let on_line = move |me: &Arc<Codex>, incoming: Incoming<'_>| match incoming {
        Incoming::Message(message) => translate.on(me, message),
        Incoming::Oversized(bytes) => translate.up(oversized_notice(bytes)),
    };

    read_lines(stdout, "dune-codex-read", codex, on_line, on_end)
}
