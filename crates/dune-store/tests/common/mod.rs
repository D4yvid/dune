//! Builders shared by the store integration tests.
#![allow(dead_code, clippy::unwrap_used)]

use dune_store::Store;
use dune_store::profiles::{self, ProfileRow};
use dune_store::sessions::{self, SessionRow};

pub fn open_store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();

    (dir, store)
}

pub fn profile_row(id: &str, name: &str) -> ProfileRow {
    ProfileRow {
        id: id.into(),
        name: name.into(),
        engine: "claude-code".into(),
        account: "main".into(),
        model: None,
        command: None,
        created_at: 1,
    }
}

/// An idle project-root session of profile `pr1`.
pub fn session_row(id: &str) -> SessionRow {
    SessionRow {
        id: id.into(),
        project_id: None,
        profile_id: "pr1".into(),
        title: "t".into(),
        state: "idle".into(),
        error: None,
        acp_session_id: None,
        resume_token: None,
        holder_socket: None,
        last_applied_seq: 0,
        created_at: 1,
        updated_at: 1,
        mode: "project-root".into(),
        workdir: None,
        branch: None,
        base_branch: None,
        mcp_token_hash: None,
        cut: false,
    }
}

/// A store holding profile `pr1` and session `s1`.
pub async fn store_with_session() -> (tempfile::TempDir, Store) {
    let (dir, store) = open_store();

    store
        .write(|tx| {
            profiles::insert_profile(tx, &profile_row("pr1", "default"))?;
            sessions::insert_session(tx, &session_row("s1"))
        })
        .await
        .unwrap();

    (dir, store)
}
