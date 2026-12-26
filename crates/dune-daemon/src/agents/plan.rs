//! The holder request and the open meta of a session's agent.

use std::collections::BTreeMap;

use serde_json::json;

use super::HolderRequest;
use super::connect::Plan;
use super::delete::folder_name;
use super::instructions::instructions;
use super::mcp_server::dune_mcp_server;
use super::mcp_token::TokenSlot;
use super::profiles::{engine_argv, engine_kind};
use super::seed::corrupt;
use dune_store::sessions::SessionRow;

use super::session::Actor;
use crate::server::{Failure, SharedState};

impl Actor {
    /// The holder request and the open meta for this session.
    pub(super) fn plan(
        &self,
        app: &SharedState,
        token: &str,
        slot: TokenSlot,
    ) -> Result<Plan, Failure> {
        let project = self.row.project_id.as_deref();
        let base = worktree_base(&self.row);
        let folder = self
            .project
            .as_ref()
            .and_then(|project| folder_name(&project.path));

        Ok(Plan {
            request: HolderRequest {
                session: self.row.id.clone(),
                engine_argv: engine_argv(&self.profile).map_err(corrupt)?,
                engine_kind: engine_kind(&self.profile).map_err(corrupt)?,
                project: folder,
                account: Some(self.profile.account.clone()),
                env: BTreeMap::new(),
                worktree: self.row.mode == "worktree",
            },
            mcp_servers: vec![dune_mcp_server(
                &app.services.dune_bin,
                &app.mcp_socket,
                token,
                base.as_deref(),
            )],
            token: slot,
            worktree_base: base,
            meta: json!({
                "model": self.profile.model,
                "permission_mode": "bypassPermissions",
                "resume": self.row.resume_token,
                "instructions": instructions(&self.profile.name, project, &self.row.id),
            }),
        })
    }
}

/// The base branch of a worktree session; `None` for any other. A late cleanup of a start
/// passes it on, so a merged branch goes with its worktree.
pub(super) fn worktree_base(row: &SessionRow) -> Option<String> {
    row.base_branch.clone().filter(|_| row.mode == "worktree")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(mode: &str, base: Option<&str>) -> SessionRow {
        SessionRow {
            id: "s_0000000000000001".into(),
            project_id: Some("p".into()),
            profile_id: "e".into(),
            title: String::new(),
            state: "idle".into(),
            error: None,
            acp_session_id: None,
            resume_token: None,
            holder_socket: None,
            last_applied_seq: 0,
            created_at: 0,
            updated_at: 0,
            mode: mode.into(),
            workdir: None,
            branch: None,
            base_branch: base.map(str::to_owned),
            mcp_token_hash: None,
            cut: false,
        }
    }

    #[test]
    fn only_a_worktree_row_has_a_base() {
        assert_eq!(
            worktree_base(&row("worktree", Some("main"))).as_deref(),
            Some("main")
        );
        assert_eq!(worktree_base(&row("project-root", Some("main"))), None);
        assert_eq!(worktree_base(&row("worktree", None)), None);
    }
}
