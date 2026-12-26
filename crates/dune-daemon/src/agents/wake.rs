//! Waking the stored sessions of an account whose sleep is over (the clock's side of
//! `agents::sleep`).

use dune_core::quota::{Wake, wake_action};
use dune_store::sessions::{self, SessionRow};

use super::queue::PromptQueue;
use super::seed;
use super::session::{Op, Seed};
use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

/// Wakes a stored session of an account whose sleep is over: a live task is told; one without a
/// task wakes `idle` in the store when it has nothing to do (no agent starts only to sit idle),
/// else gets a task, which brings its agent up. A session being deleted is skipped, and one
/// being closed stays closed.
pub(crate) async fn wake_session(state: &SharedState, row: &SessionRow) {
    if let Err(failure) = wake(state, row).await {
        tracing::warn!(session = %row.id, error = failure.message(), "cannot wake the session");
    }
}

async fn wake(state: &SharedState, row: &SessionRow) -> Result<(), Failure> {
    if state.sessions.is_deleting(&row.id) {
        return Ok(());
    }

    if !state.sessions.is_live(&row.id) {
        let seed = seed::load(state, &row.id).await?;

        // Judged on the row as loaded now, not as the account listing had it: a close or a
        // wake may have come in between.
        if seed.row.state != "sleeping" {
            return forget_cut(state, &seed.row).await;
        }

        let queued = !PromptQueue::from_items(&seed.items).is_empty();
        let idle = wake_action(usize::from(queued), seed.row.cut) == Wake::Idle;

        if idle && !state.sessions.is_live(&row.id) && !state.sessions.is_deleting(&row.id) {
            return wake_idle(state, seed).await;
        }
    }

    let ops = state.sessions.revive(state, &row.id).await?;

    let _ = ops.send(Op::Wake);

    Ok(())
}

/// A session without a task that has nothing to do leaves `sleeping` for `idle` in the store; no
/// agent starts. The move only happens from `sleeping`, so a close that came first stays closed.
async fn wake_idle(state: &SharedState, seed: Seed) -> Result<(), Failure> {
    let (id, now) = (seed.row.id.clone(), now_ms());
    let moved = state
        .store
        .write(move |tx| sessions::set_state_if(tx, &id, "sleeping", "idle", now))
        .await
        .map_err(|error| Failure::internal(&error))?;

    if moved {
        let mut row = seed.row;

        row.state = "idle".to_owned();
        row.error = None;
        row.updated_at = now;
        seed::announce(state, &row, seed.engine);
    }

    Ok(())
}

/// A session that is not asleep keeps no mark of a turn the limit cut.
async fn forget_cut(state: &SharedState, row: &SessionRow) -> Result<(), Failure> {
    if !row.cut {
        return Ok(());
    }

    let id = row.id.clone();

    state
        .store
        .write(move |tx| sessions::set_cut(tx, &id, false))
        .await
        .map_err(|error| Failure::internal(&error))
}
