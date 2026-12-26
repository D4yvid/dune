//! `dune acp fake`: a scripted ACP agent that drives every test of the runtime.
//!
//! The prompt text picks the behavior (the whole trimmed text must match, so ordinary prose
//! is never mistaken for a keyword):
//!
//! - any other text: an `agent_message_chunk` `"echo: <text>"`, one `tool_call` (`kind: "read"`,
//!   title `"Read README.md"`) that completes, then `end_turn`;
//! - `sleep <secs>`: an `agent_message_chunk` `"tick <n>"` once per second for `secs` seconds.
//!   `_dune/steer` joins the turn: the agent emits `_dune_steer_taken {messageIndex}` and
//!   `"steered: <text>"`. `session/cancel` ends it with `stopReason: "cancelled"`;
//! - `crash`: writes `boom` to stderr and exits with status 3;
//! - `flood <mib>`: one agent message line of that many MiB (capped at 1024 MiB);
//! - `ask`: `session/request_permission` with the allow/always/reject options, then
//!   `"answer: <optionId>"` (`"answer: cancelled"` when the client cancels);
//! - `instructions`: echoes the instructions `session/new` carried in `_meta.dune.instructions`
//!   (an empty message when there were none);
//! - `pwd`: an `agent_message_chunk` `"cwd: <current dir>"`.
//!
//! - `mcp-servers`: one `"mcp: <name> <command> <args>"` message per MCP server `session/new`
//!   carried;
//! - `mcp-env`: `"mcp-env: <name>=<value>"` per env entry of the first server (test-only: how a
//!   test learns the token it was given);
//! - `mcp <tool> <json args>`: starts the first server, runs `initialize`,
//!   `notifications/initialized` and `tools/call`, then `"mcp: <text>"` (`"mcp error: <text>"`
//!   when the tool failed).
//!
//! A `session/prompt` while a turn runs is refused with `a turn is already running`; queueing
//! belongs to the daemon.
//!
//! The first `session/new` announces the resume token `fake-<n>`. A session opened with
//! `_meta.dune.resume` set announces that token again and echoes `resumed <token>` on its
//! first prompt.

mod dispatch;
mod mcp;
mod pwd;
mod sleep;

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};

use serde_json::{Value, json};

use crate::fake_script::Script;
use crate::launch::Started;
use crate::{AcpOut, Backend, Choice, Done, McpServer, block_text, locked, permission_options};

const CRASH_STATUS: i32 = 3;
const BUSY: &str = "a turn is already running";

pub(crate) struct Fake {
    inner: Arc<Inner>,
}

struct Inner {
    acp: AcpOut,
    session: String,
    instructions: String,
    mcp: Vec<McpServer>,
    resume: Mutex<Option<String>>,
    turn: Mutex<Turn>,
    wake: Condvar,
}

#[derive(Default)]
struct Turn {
    running: bool,
    /// A `sleep` turn, the only one a steer can join.
    sleeping: bool,
    cancelled: bool,
    steers: VecDeque<(String, Option<u64>)>,
}

impl Fake {
    pub(crate) fn start(acp: AcpOut, session: &str, created: u64, choice: &Choice) -> Started {
        let token = choice
            .resume
            .clone()
            .unwrap_or_else(|| format!("fake-{created}"));

        let inner = Inner {
            acp,
            session: session.to_owned(),
            instructions: choice.instructions.clone().unwrap_or_default(),
            mcp: choice.mcp_servers.clone(),
            resume: Mutex::new(choice.resume.clone()),
            turn: Mutex::new(Turn::default()),
            wake: Condvar::new(),
        };

        Started {
            backend: Arc::new(Self {
                inner: Arc::new(inner),
            }),
            resume: Some(token),
        }
    }
}

impl Backend for Fake {
    fn prompt(&self, blocks: &[Value], _choice: &Choice, done: Done) {
        let inner = &self.inner;

        if !inner.begin_turn() {
            done(Err(BUSY.to_owned()));

            return;
        }

        let done = Inner::closing(inner, done);
        let text = blocks
            .iter()
            .filter_map(block_text)
            .collect::<Vec<_>>()
            .join("\n");

        let resumed = locked(&inner.resume).take();

        if let Some(token) = resumed {
            inner.chunk(&format!("resumed {token}"));
        }

        Inner::dispatch(inner, Script::parse(&text), done);
    }

    fn cancel(&self) {
        let mut turn = locked(&self.inner.turn);

        if turn.running {
            turn.cancelled = true;
            self.inner.wake.notify_all();
        }
    }

    fn models(&self) -> Value {
        json!({
            "currentModelId": "fake",
            "availableModels": [{"modelId": "fake", "name": "Fake"}],
        })
    }

    fn steer(&self, blocks: &[Value], message_index: Option<u64>, reply: Done) {
        let text = blocks
            .iter()
            .filter_map(block_text)
            .collect::<Vec<_>>()
            .join("\n");

        let mut turn = locked(&self.inner.turn);

        if !turn.sleeping {
            reply(Err("there is no running turn to steer".to_owned()));

            return;
        }

        turn.steers.push_back((text, message_index));
        self.inner.wake.notify_all();
        reply(Ok(json!({})));
    }
}

fn end_turn(done: Done) {
    done(Ok(json!({"stopReason": "end_turn"})));
}

fn crash() -> ! {
    eprintln!("boom");

    std::process::exit(CRASH_STATUS)
}

impl Inner {
    fn chunk(&self, text: &str) {
        self.acp.update(
            &self.session,
            json!({
                "sessionUpdate": "agent_message_chunk",
                "content": {"type": "text", "text": text},
            }),
        );
    }

    fn echo(&self, text: &str, done: Done) {
        let tool = json!({"toolCallId": "fake-tool-1", "title": "Read README.md", "kind": "read"});
        let mut started = tool.clone();
        let mut finished = json!({"toolCallId": "fake-tool-1", "status": "completed"});

        started["sessionUpdate"] = json!("tool_call");
        started["status"] = json!("in_progress");
        finished["sessionUpdate"] = json!("tool_call_update");

        self.chunk(&format!("echo: {text}"));
        self.acp.update(&self.session, started);
        self.acp.update(&self.session, finished);
        end_turn(done);
    }

    fn ask(&self, done: Done) {
        let acp = self.acp.clone();
        let session = self.session.clone();
        let tool_call = json!({"toolCallId": "fake-tool-2", "title": "Run ls", "kind": "execute"});

        self.acp.ask_permission(
            &self.session,
            tool_call,
            permission_options(),
            move |chosen, _| {
                let answer = chosen.unwrap_or_else(|| "cancelled".to_owned());

                acp.update(
                    &session,
                    json!({
                        "sessionUpdate": "agent_message_chunk",
                        "content": {"type": "text", "text": format!("answer: {answer}")},
                    }),
                );
                end_turn(done);
            },
        );
    }

    /// Marks a turn as running; `false` when one already is.
    fn begin_turn(&self) -> bool {
        let mut turn = locked(&self.turn);

        if turn.running {
            return false;
        }

        turn.running = true;

        true
    }

    /// `done`, preceded by the end of the turn: steers accepted but not yet delivered are
    /// delivered under the same lock that stops accepting them, so none is lost.
    fn closing(this: &Arc<Self>, done: Done) -> Done {
        let inner = Arc::clone(this);

        Box::new(move |result| {
            inner.finish_turn();
            done(result);
        })
    }

    fn finish_turn(&self) {
        let mut turn = locked(&self.turn);

        while let Some((text, index)) = turn.steers.pop_front() {
            self.deliver_steer(&text, index);
        }

        *turn = Turn::default();
    }
}
