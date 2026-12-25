// Adapted from moe (crates/moe-adapters/src/codex.rs), AGPL-3.0-only.
//! `codex app-server`'s stdout, one JSON-RPC message at a time: answers to our requests, its
//! own requests (approvals), and notifications as ACP updates.

use std::collections::{HashMap, HashSet};
use std::process::ChildStdout;
use std::sync::{Arc, Weak};

use serde_json::{Value, json};

use super::Codex;
use super::items::plan;
use super::quota::{codex_quota_error, quota_metadata};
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

/// `_meta.dune` for a finished turn: the quota error, else the failure of a failed turn.
fn dune_meta(turn: &Value, failed: bool, quota: Option<String>) -> Option<Value> {
    if let Some(message) = quota {
        return Some(json!({"quotaError": quota_metadata(message, turn["completedAt"].as_i64())}));
    }

    failed.then(|| {
        json!({"turnError": {
            "source": "codex",
            "message": turn["error"]["message"].as_str().unwrap_or("turn failed"),
            "code": turn["error"]["codexErrorInfo"],
        }})
    })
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
            (None, Some(id)) => {
                self.reject_quota(me, id, message);
                me.rpc.resolve(message);
            }
            (Some(method), Some(id)) => self.server_request(me, method, id, params),
            (Some(method), None) => self.notification(me, method, params),
            (None, None) => tracing::debug!("a codex message without a method or an id"),
        }
    }

    fn notification(&mut self, me: &Codex, method: &str, params: &Value) {
        match method {
            "turn/started" => {
                // A usage limit announced between turns belongs to no turn: show it.
                self.drop_quota(me);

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
            "error" => self.error(me, params),
            other => tracing::trace!(method = other, "codex notification ignored"),
        }
    }

    /// `turn/start` refused with a usage limit: no turn began, so the prompt is answered with
    /// the quota error (the daemon replays it after the reset), not with an RPC error.
    fn reject_quota(&self, me: &Codex, id: &Value, message: &Value) {
        if me.rpc.method_of(id).as_deref() != Some("turn/start") {
            return;
        }

        let Some(quota) = message.get("error").and_then(codex_quota_error) else {
            return;
        };

        let done = locked(&me.turn).take_unstarted();

        if let Some(done) = done {
            me.show_held_quota();
            tracing::warn!("codex rejected the turn: usage limit");
            done(Ok(json!({
                "stopReason": "end_turn",
                "_meta": {"dune": {"quotaError": quota_metadata(quota, None)}},
            })));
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

    /// Shows a held usage-limit error that no quota answer will carry.
    fn show_quota(&self, held: Option<String>) {
        if let Some(message) = held {
            self.chunk(
                "agent_message_chunk",
                &json!(format!("\n\n**Codex:** {message}\n")),
            );
        }
    }

    fn drop_quota(&self, me: &Codex) {
        let held = locked(&me.turn).take_quota();

        self.show_quota(held);
    }

    /// The usage-limit error of a failed turn, from the turn or the notification that came
    /// first; any other failure is shown once, unless a notification already showed it.
    fn failure(&mut self, me: &Codex, turn: &Value, failed: bool) -> Option<String> {
        let held = locked(&me.turn).take_quota();

        if !failed {
            self.show_quota(held);

            return None;
        }

        let quota = codex_quota_error(&turn["error"]).or(held);
        let message = turn["error"]["message"].as_str().unwrap_or("turn failed");

        if quota.is_none() && !self.shown_errors.contains(message) {
            self.chunk(
                "agent_message_chunk",
                &json!(format!("\n\n**Error:** {message}")),
            );
        }

        quota
    }

    /// `turn/completed`: the prompt response, `cancelled` when it was stopped.
    fn completed(&mut self, me: &Codex, turn: &Value) {
        let status = turn["status"].as_str().unwrap_or("completed");
        let finished = locked(&me.turn).complete(turn["id"].as_str());
        let cancelled = finished.as_ref().is_some_and(|(_, cancelled)| *cancelled);

        let failed = status == "failed" && !cancelled;
        let quota = self.failure(me, turn, failed);

        self.streamed.clear();
        self.shown_errors.clear();

        let Some((done, cancelled)) = finished else {
            // Another turn's end answers nobody, and nothing else will carry its quota.
            self.show_quota(quota);
            tracing::debug!(status, "a codex turn ended with no prompt waiting");

            return;
        };

        let stop = if cancelled || status == "interrupted" {
            "cancelled"
        } else {
            "end_turn"
        };

        let (input, output) = self.usage;
        let mut result = json!({
            "stopReason": stop,
            "usage": {"inputTokens": input, "outputTokens": output, "totalTokens": input + output},
        });

        if let Some(meta) = dune_meta(turn, failed, quota) {
            result["_meta"] = json!({"dune": meta});
        }

        tracing::info!(status, stop, "codex turn completed");
        done(Ok(result));
    }

    /// An `error` notification: shown once, unless Codex retries on its own; a usage limit is
    /// held until the turn completes.
    fn error(&mut self, me: &Codex, params: &Value) {
        let error = params.get("error").unwrap_or(params);
        let message = error["message"]
            .as_str()
            .or_else(|| params["message"].as_str())
            .unwrap_or("error");

        if params["willRetry"] == true {
            tracing::debug!(%message, "codex error, retried by codex");

            return;
        }

        tracing::warn!(%message, "codex error notification");

        if let Some(quota) = codex_quota_error(error) {
            locked(&me.turn).hold_quota(quota);

            return;
        }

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
