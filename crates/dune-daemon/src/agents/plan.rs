//! The holder request and the open meta of a session's agent.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;

use super::HolderRequest;
use super::connect::Plan;
use super::instructions::instructions;
use super::profiles::{engine_argv, engine_kind};
use super::seed::corrupt;
use super::session::Actor;
use crate::server::Failure;

impl Actor {
    /// The holder request and the open meta for this session.
    pub(super) fn plan(&self) -> Result<Plan, Failure> {
        let project = self.row.project_id.as_deref();
        let folder = self.project.as_ref().and_then(|project| {
            Path::new(&project.path)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });

        Ok(Plan {
            request: HolderRequest {
                session: self.row.id.clone(),
                engine_argv: engine_argv(&self.profile).map_err(corrupt)?,
                engine_kind: engine_kind(&self.profile).map_err(corrupt)?,
                project: folder,
                account: Some(self.profile.account.clone()),
                env: BTreeMap::new(),
                worktree: false,
            },
            meta: json!({
                "model": self.profile.model,
                "permission_mode": "bypassPermissions",
                "resume": self.row.resume_token,
                "instructions": instructions(&self.profile.name, project, &self.row.id),
            }),
        })
    }
}
