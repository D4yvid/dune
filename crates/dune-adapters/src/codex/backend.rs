// Adapted from moe (crates/moe-adapters/src/codex.rs), AGPL-3.0-only.
//! Prompts, steers and cancels as app-server turns.
//!
//! A steer counts as taken when Codex accepts `turn/steer`: it then holds the input for the
//! running turn, which goes on until the model has read it. `_dune_steer_taken` goes out
//! before the steer's own reply.

use serde_json::{Value, json};

use super::Codex;
use super::models;
use super::turn::BUSY;
use crate::{Backend, Choice, Done, block_text, locked};

/// ACP prompt blocks → app-server `UserInput`s.
fn user_input(blocks: &[Value]) -> Vec<Value> {
    blocks
        .iter()
        .filter_map(|block| match block["type"].as_str() {
            Some("image") => {
                let mime = block["mimeType"].as_str().unwrap_or("image/png");
                let data = block["data"].as_str().unwrap_or_default();

                Some(json!({"type": "image", "url": format!("data:{mime};base64,{data}")}))
            }
            _ => block_text(block)
                .map(|text| json!({"type": "text", "text": text, "text_elements": []})),
        })
        .collect()
}

impl Codex {
    /// The `turn/start` answer names the turn; an error means no turn began, so none will
    /// complete: the prompt ends with it.
    fn turn_answer(&self) -> Done {
        let weak = self.this.clone();

        Box::new(move |result| {
            let Some(me) = weak.upgrade() else {
                return;
            };

            match result {
                Ok(answer) => {
                    if let Some(id) = answer["turn"]["id"].as_str() {
                        me.turn_started(id);
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "codex turn/start failed");

                    me.show_held_quota();

                    let done = locked(&me.turn).take_failed();

                    if let Some(done) = done {
                        done(Err(error));
                    }
                }
            }
        })
    }
}

impl Backend for Codex {
    fn prompt(&self, blocks: &[Value], choice: &Choice, done: Done) {
        if let Some(model) = &choice.model {
            *locked(&self.model) = Some(model.clone());
        }

        let refused = locked(&self.turn).begin(done).err();

        if let Some(done) = refused {
            done(Err(BUSY.to_owned()));

            return;
        }

        let mut params = json!({"threadId": self.thread_id(), "input": user_input(blocks)});
        let model = locked(&self.model).clone();

        if let Some(model) = model {
            params["model"] = json!(model);
        }

        self.rpc.request("turn/start", params, self.turn_answer());
    }

    fn cancel(&self) {
        let interrupt = locked(&self.turn).cancel();

        match interrupt {
            Some(turn) => self.interrupt(&turn),
            None => tracing::debug!("cancel before codex named the turn (or with none running)"),
        }
    }

    fn models(&self) -> Value {
        let listed = locked(&self.models).clone();
        let pick = locked(&self.model).clone();

        models::with_current(&listed, pick.as_deref())
    }

    fn steer(&self, blocks: &[Value], message_index: Option<u64>, reply: Done) {
        let running = locked(&self.turn).steerable();
        let Some(turn) = running else {
            reply(Err("no turn running".to_owned()));

            return;
        };

        let params = json!({
            "threadId": self.thread_id(),
            "input": user_input(blocks),
            "expectedTurnId": turn,
        });

        let (acp, session) = (self.acp.clone(), self.session.clone());

        tracing::info!(%turn, "codex turn/steer");
        // A turn that already ended answers with an error; the client then queues the message.
        self.rpc.request(
            "turn/steer",
            params,
            Box::new(move |result| {
                if let (Ok(_), Some(index)) = (&result, message_index) {
                    acp.update(
                        &session,
                        json!({"sessionUpdate": "_dune_steer_taken", "messageIndex": index}),
                    );
                }

                reply(result);
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_blocks_become_text_and_image_inputs() {
        let blocks = [
            json!({"type": "text", "text": "look"}),
            json!({"type": "image", "mimeType": "image/jpeg", "data": "AA=="}),
            json!({"type": "resource_link", "uri": "file:///work/a.rs"}),
            json!({"type": "audio"}),
        ];

        assert_eq!(
            user_input(&blocks),
            [
                json!({"type": "text", "text": "look", "text_elements": []}),
                json!({"type": "image", "url": "data:image/jpeg;base64,AA=="}),
                json!({"type": "text", "text": "@/work/a.rs", "text_elements": []}),
            ]
        );
    }
}
