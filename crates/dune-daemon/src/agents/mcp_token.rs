//! The session's MCP token: a new one for every connect, none once the session closes.

use std::sync::Arc;

use dune_proto::ErrorCode;
use dune_store::{StoreError, sessions};

use super::Spawner;
use super::connect::Plan;
use super::projects::unavailable;
use super::session::Actor;
use crate::mcp::token::{new_token, token_hash};
use crate::server::{Failure, SharedState};

/// Where a connect stores the hash of the token it hands to its agent.
pub(super) struct TokenSlot {
    app: SharedState,
    session: String,
    hash: String,
}

impl TokenSlot {
    /// Stores the hash: from here on the new token works, and the old one does not.
    pub async fn record(&self) -> Result<(), StoreError> {
        self.write(Some(self.hash.clone())).await
    }

    /// Ends the token of a start that was cancelled. A failed write is logged.
    pub async fn clear(&self) {
        if let Err(error) = self.write(None).await {
            tracing::error!(%error, session = %self.session, "cannot clear the MCP token");
        }
    }

    async fn write(&self, hash: Option<String>) -> Result<(), StoreError> {
        let id = self.session.clone();

        self.app
            .store
            .write(move |tx| sessions::set_mcp_token(tx, &id, hash.as_deref()))
            .await
    }
}

impl Actor {
    /// Everything a connect needs: the spawner, and the plan with a new MCP token. The connect
    /// stores the token's hash once its holder runs, before `session/new` hands the token to
    /// the agent. (A re-attach does not come through here: the running agent keeps its token.)
    pub(super) fn prepare_connect(
        &self,
        app: &SharedState,
    ) -> Result<(Plan, Arc<dyn Spawner>), Failure> {
        let spawner = app.spawner.clone().ok_or_else(unavailable)?;
        let token = new_token().map_err(|error| {
            tracing::error!(%error, "cannot make an MCP token");

            Failure::new(ErrorCode::Internal, "cannot make an MCP token")
        })?;
        let slot = TokenSlot {
            app: app.clone(),
            session: self.row.id.clone(),
            hash: token_hash(&token),
        };

        Ok((self.plan(app, &token, slot)?, spawner))
    }

    /// Ends the session's token: no agent can call the daemon with it any more.
    pub(super) async fn clear_token(&mut self, app: &SharedState) {
        self.row.mcp_token_hash = None;

        let slot = TokenSlot {
            app: app.clone(),
            session: self.row.id.clone(),
            hash: String::new(),
        };

        slot.clear().await;
    }
}
