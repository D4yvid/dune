//! `session/new`: starts the session's backend.

use std::path::Path;

use serde_json::{Value, json};

use super::Server;
use crate::claude::Claude;
use crate::codex::Codex;
use crate::fake::Fake;
use crate::launch::{Launch, Started};
use crate::{AdapterError, AdapterKind, Choice};

impl Server {
    pub(super) fn new_session(&mut self, id: &Value, params: &Value) {
        self.created += 1;

        let session = format!("{}-{}", self.kind.as_str(), self.created);
        let choice = Choice::from_meta(params);

        tracing::info!(?choice, "session/new");

        let cwd = params["cwd"].as_str().map(Path::new);

        match self.start(&session, cwd, &choice) {
            Ok(started) => {
                let models = started.backend.models();

                self.sessions.insert(session.clone(), started.backend);
                self.acp
                    .reply(id, Ok(json!({"sessionId": session, "models": models})));

                if let Some(token) = started.resume {
                    self.acp.resume_token(&session, &token);
                }
            }
            Err(error) => {
                tracing::error!(%error, "backend failed to start");
                self.acp.reply(id, Err(error.to_string()));
            }
        }
    }

    fn start(
        &self,
        session: &str,
        cwd: Option<&Path>,
        choice: &Choice,
    ) -> Result<Started, AdapterError> {
        if self.kind == AdapterKind::Fake {
            return Ok(Fake::start(self.acp.clone(), session, self.created, choice));
        }

        // `serve_with` found the binary before reading any input.
        let Some(program) = &self.program else {
            return Err(AdapterError::Backend("no engine binary".to_owned()));
        };

        let launch = Launch {
            program,
            cwd,
            on_exit: self.engine_exit(),
        };

        if self.kind == AdapterKind::Claude {
            Claude::start(self.acp.clone(), session, launch, choice)
        } else {
            Codex::start(self.acp.clone(), session, launch, choice)
        }
    }
}
