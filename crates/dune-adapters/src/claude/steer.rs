// Adapted from moe (crates/moe-adapters/src/claude.rs), AGPL-3.0-only.
//! User lines to `claude`: the prompt, the steer that joins a running turn, and the interrupt.
//!
//! Lock order: `order` → `turn`; `stdin` is a leaf. Neither `turn` nor `order` is held while a
//! reply or `done` callback runs, so callbacks may re-enter the adapter. A steer enters `turn`
//! before its pipe write and is undone if the write fails, so the reader never sees its echo
//! first.

use std::hash::{BuildHasher, Hasher};

use serde_json::{Value, json};

use super::Claude;
use super::control::{background_request, interrupt_request, next_id, try_write_line, write_line};
use crate::{Done, block_text, locked};

/// Text that Claude Code would run as a slash command: a `/`, a letter, then a command-like
/// word. Engine slash commands never run inside dune (an owner decision). Claude Code does not
/// trim its input, so one leading space stops the parse and leaves the meaning alone.
pub(super) fn neutralize_slash(text: &str) -> String {
    let command = text.strip_prefix('/').is_some_and(|rest| {
        let mut chars = rest.chars();
        let first = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
        let tail = chars.find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '-')));

        first && tail.is_none_or(char::is_whitespace)
    });

    if command {
        format!(" {text}")
    } else {
        text.to_owned()
    }
}

/// ACP prompt blocks → Claude message content. Every text block is guarded against
/// slash-command parsing, wherever it sits in the message.
pub(super) fn content(blocks: &[Value]) -> Vec<Value> {
    let mut content = unguarded(blocks);

    for block in &mut content {
        if let Some(text) = block["text"].as_str() {
            block["text"] = json!(neutralize_slash(text));
        }
    }

    content
}

fn unguarded(blocks: &[Value]) -> Vec<Value> {
    blocks
        .iter()
        .filter_map(|block| match block["type"].as_str() {
            Some("image") => Some(json!({"type": "image", "source": {
                "type": "base64", "media_type": block["mimeType"], "data": block["data"],
            }})),
            _ => block_text(block).map(|text| json!({"type": "text", "text": text})),
        })
        .collect()
}

/// The prompt's user line; the CLI echoes it with `uuid` when it takes the prompt in.
pub(super) fn prompt_line(uuid: &str, blocks: &[Value]) -> Value {
    json!({"type": "user", "uuid": uuid, "message": {"role": "user", "content": content(blocks)}})
}

/// A user message that joins the running turn: a plain stream-json user message with
/// `priority: "next"` (no `control_request` exists for it).
fn steer_line(uuid: &str, blocks: &[Value]) -> Value {
    json!({
        "type": "user",
        "uuid": uuid,
        "priority": "next",
        "parent_tool_use_id": null,
        "message": {"role": "user", "content": content(blocks)},
    })
}

/// A random v4-shaped uuid, for the echo of a prompt or a steer.
pub(super) fn uuid4() -> String {
    let half = || {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();

        hasher.write_u64(next_id());
        hasher.finish()
    };

    let (a, b) = (half(), half());

    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        a >> 32,
        (a >> 16) & 0xffff,
        a & 0xfff,
        ((b >> 48) & 0x3fff) | 0x8000,
        b & 0xffff_ffff_ffff
    )
}

impl Claude {
    /// Writes a steer into the running turn; `reply` runs with no lock held.
    pub(super) fn steer_turn(&self, blocks: &[Value], message_index: Option<u64>, reply: Done) {
        let result = self.write_steer(blocks, message_index);

        reply(result);
    }

    fn write_steer(&self, blocks: &[Value], message_index: Option<u64>) -> Result<Value, String> {
        // `order` keeps this write ahead of a later cancel's; `turn` is only held for
        // bookkeeping, never across the pipe write.
        let _order = locked(&self.order);
        let (running, shells) = {
            let turn = locked(&self.turn);

            (turn.steerable(), !turn.fg_bash.is_empty())
        };

        if !running {
            return Err("no turn running".to_owned());
        }

        // A Bash in the foreground would hold the steer until it ends: move it to the
        // background first. The CLI then reads the steer at once.
        if shells {
            tracing::info!("steer while a Bash runs: moving it to the background");
            write_line(&self.stdin, &background_request());
        }

        let uuid = uuid4();

        tracing::info!(%uuid, "claude steer");
        locked(&self.turn)
            .steers
            .insert(uuid.clone(), message_index);

        match try_write_line(&self.stdin, &steer_line(&uuid, blocks)) {
            Ok(()) => Ok(json!({"uuid": uuid})),
            Err(error) => {
                locked(&self.turn).steers.remove(&uuid);

                Err(error.to_string())
            }
        }
    }

    /// Interrupts the turn; a result already held ends the prompt as `cancelled`.
    pub(super) fn cancel_turn(&self) {
        let finished = {
            let _order = locked(&self.order);

            {
                let mut turn = locked(&self.turn);

                turn.cancelled = true;
                turn.steers.clear();
            }

            tracing::info!("interrupting claude");
            write_line(&self.stdin, &interrupt_request());

            let mut turn = locked(&self.turn);

            if let Some(result) = &mut turn.result {
                result["stopReason"] = json!("cancelled");
            }

            turn.cancel_untaken();

            turn.take_finish()
        };

        if let Some((done, result)) = finished {
            done(Ok(result));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slash_command_shaped_prompt_is_neutralized() {
        assert_eq!(neutralize_slash("/compact"), " /compact");
        assert_eq!(neutralize_slash("/review-pr:x now"), " /review-pr:x now");
        assert_eq!(
            neutralize_slash("please run /compact"),
            "please run /compact"
        );
        assert_eq!(neutralize_slash("/etc/hosts is odd"), "/etc/hosts is odd");
        assert_eq!(neutralize_slash("/ 1"), "/ 1");

        let blocks = [json!({"type": "text", "text": "/compact"})];

        assert_eq!(content(&blocks)[0]["text"], " /compact");
    }

    #[test]
    fn every_text_block_is_guarded_whatever_comes_first() {
        let image = json!({"type": "image", "mimeType": "image/png", "data": "AA=="});
        let command = json!({"type": "text", "text": "/compact"});
        let intro = json!({"type": "text", "text": "intro"});

        assert_eq!(content(&[image, command.clone()])[1]["text"], " /compact");

        let two = content(&[intro, command.clone()]);

        assert_eq!(two[0]["text"], "intro");
        assert_eq!(two[1]["text"], " /compact");
        assert_eq!(
            steer_line("u", &[command])["message"]["content"][0]["text"],
            " /compact"
        );
    }

    #[test]
    fn a_steer_is_a_next_priority_user_message() {
        let blocks = [
            json!({"type": "text", "text": "also this"}),
            json!({"type": "image", "mimeType": "image/png", "data": "AA=="}),
        ];

        assert_eq!(
            steer_line("u-1", &blocks),
            json!({"type": "user", "uuid": "u-1", "priority": "next", "parent_tool_use_id": null,
            "message": {"role": "user", "content": [
                {"type": "text", "text": "also this"},
                {"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "AA=="}},
            ]}})
        );

        let uuid = uuid4();

        assert_eq!(
            (uuid.len(), uuid.as_bytes()[14], uuid.split('-').count()),
            (36, b'4', 5)
        );
        assert_ne!(uuid, uuid4());
    }
}
