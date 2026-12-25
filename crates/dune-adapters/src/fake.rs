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
//! - `flood <mib>`: one agent message line of that many MiB;
//! - `ask`: `session/request_permission` with the allow/always/reject options, then
//!   `"answer: <optionId>"` (`"answer: cancelled"` when the client cancels);
//! - `instructions`: echoes the instructions `session/new` carried in `_meta.dune.instructions`
//!   (an empty message when there were none).
//!
//! The first `session/new` announces the resume token `fake-<n>`. A session opened with
//! `_meta.dune.resume` set announces that token again and echoes `resumed <token>` on its
//! first prompt.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::fake_script::Script;
use crate::serve::Started;
use crate::{AcpOut, Backend, Choice, Done, block_text, locked, permission_options};

const MIB: usize = 1 << 20;
const CRASH_STATUS: i32 = 3;

pub(crate) struct Fake {
    inner: Arc<Inner>,
}

struct Inner {
    acp: AcpOut,
    session: String,
    instructions: String,
    resume: Mutex<Option<String>>,
    turn: Mutex<Turn>,
    wake: Condvar,
}

#[derive(Default)]
struct Turn {
    running: bool,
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
        let text = blocks
            .iter()
            .filter_map(block_text)
            .collect::<Vec<_>>()
            .join("\n");

        if let Some(token) = locked(&inner.resume).take() {
            inner.chunk(&format!("resumed {token}"));
        }

        match Script::parse(&text) {
            Script::Echo(text) => inner.echo(&text, done),
            Script::Sleep(secs) => Inner::sleep(inner, secs, done),
            Script::Crash => crash(),
            Script::Flood(mib) => {
                inner.chunk(&"x".repeat(mib * MIB));
                end_turn(done);
            }
            Script::Ask => inner.ask(done),
            Script::Instructions => {
                inner.chunk(&inner.instructions);
                end_turn(done);
            }
        }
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

        if !turn.running {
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

    /// Starts the sleeping turn on its own thread, so the frame keeps reading steers and cancels.
    fn sleep(this: &Arc<Self>, secs: u64, done: Done) {
        locked(&this.turn).running = true;

        // A failed spawn drops the closure, so `done` waits in a slot both sides can reach.
        let slot = Arc::new(Mutex::new(Some(done)));
        let turn = (Arc::clone(this), Arc::clone(&slot));
        let spawned = std::thread::Builder::new()
            .name("dune-fake-sleep".to_owned())
            .spawn(move || {
                let (inner, slot) = turn;
                let reason = inner.ticks(secs);

                inner.finish_turn();

                if let Some(done) = locked(&slot).take() {
                    done(Ok(json!({"stopReason": reason})));
                }
            });

        if let Err(error) = spawned {
            this.finish_turn();

            if let Some(done) = locked(&slot).take() {
                done(Err(format!("cannot start the turn: {error}")));
            }
        }
    }

    fn ticks(&self, secs: u64) -> &'static str {
        for tick in 1..=secs {
            self.chunk(&format!("tick {tick}"));

            if !self.wait_a_second() {
                return "cancelled";
            }
        }

        "end_turn"
    }

    /// Waits one second, delivering steers as they come; `false` when the turn was cancelled.
    fn wait_a_second(&self) -> bool {
        let deadline = Instant::now() + Duration::from_secs(1);
        let mut turn = locked(&self.turn);

        loop {
            if turn.cancelled {
                return false;
            }

            while let Some((text, index)) = turn.steers.pop_front() {
                self.deliver_steer(&text, index);
            }

            let left = deadline.saturating_duration_since(Instant::now());

            if left.is_zero() {
                return true;
            }

            turn = self
                .wake
                .wait_timeout(turn, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    fn deliver_steer(&self, text: &str, index: Option<u64>) {
        self.acp.update(
            &self.session,
            json!({"sessionUpdate": "_dune_steer_taken", "messageIndex": index}),
        );
        self.chunk(&format!("steered: {text}"));
    }

    fn finish_turn(&self) {
        *locked(&self.turn) = Turn::default();
    }
}
