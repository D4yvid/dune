//! At daemon start, and on a task's first load of a session: which sessions get a task that
//! re-attaches to their holder, and what happens to the leftovers of an earlier run.

use dune_proto::model::session::SessionState;
use dune_proto::model::transcript::SessionItem;
use dune_store::sessions::{self, SessionRow};
use tokio::net::UnixStream;

use super::connect::stop_holder;
use super::queue::queued;
use super::session::Seed;
use super::{seed, stored};
use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

/// The states of sessions whose holder may still run their agent (a sleeping session's agent
/// waits for the wake).
const LIVE_STATES: [&str; 4] = ["idle", "working", "waiting_owner", "sleeping"];
/// The error of a session an earlier run left `starting`: a prompt the start carried never
/// reached the agent and is not stored, while prompts queued during the start stay queued.
const LEFT_STARTING: &str = "dune restarted while the agent was starting; send again any prompt \
                             missing from the transcript (queued prompts are kept)";

/// The holder socket of a session that may have a holder to re-attach to.
pub(super) fn candidate(row: &SessionRow) -> Option<&str> {
    let live = LIVE_STATES.contains(&row.state.as_str()) && row.acp_session_id.is_some();

    live.then_some(row.holder_socket.as_deref()).flatten()
}

/// Whether the stored session is in a turn.
fn in_turn(row: &SessionRow) -> bool {
    matches!(row.state.as_str(), "working" | "waiting_owner")
}

async fn listens(socket: &str) -> bool {
    UnixStream::connect(socket).await.is_ok()
}

/// A stored session for a new task; `live` when its holder still listens (or it is in a turn,
/// which only an attach settles), and `instruct` when
/// that holder's agent still owes the harness rule (an acp-command agent that got no prompt
/// since its connection was opened).
pub(super) async fn load(state: &SharedState, id: &str) -> Result<Seed, Failure> {
    let mut seed = seed::load(state, id).await?;
    let Some(socket) = candidate(&seed.row) else {
        return Ok(seed);
    };

    let listening = listens(socket).await;

    // A session stored in a turn gets a task that attaches even when its holder is gone: the
    // failed attach ends the turn, which nothing else would.
    seed.live = listening || in_turn(&seed.row);

    if listening && seed.profile.engine == "acp-command" {
        let id = seed.row.id.clone();
        let since = state
            .read(move |reader| sessions::connected_at(reader, &id))
            .await
            .map_err(seed::internal)?
            .unwrap_or(0);

        seed.instruct = !prompted_since(&seed.items, since);
    }

    Ok(seed)
}

/// Whether a prompt was sent at or after `since` (ms).
pub(super) fn prompted_since(items: &[SessionItem], since: u64) -> bool {
    items
        .iter()
        .any(|item| matches!(item, SessionItem::User { pending: false, at, .. } if *at >= since))
}

/// At daemon start: a task re-attaches to every session whose holder still listens, or that is
/// in a turn. A session whose holder is gone goes to `idle` (its next prompt spawns a new holder
/// with the resume token), and its queued prompts bring the agent up now. A session an earlier run left
/// `starting` has its holder stopped and goes to `error`.
pub(crate) async fn reattach_all(state: SharedState) {
    if state.spawner.is_none() {
        return;
    }

    let since = now_ms();
    let rows = match state
        .read(|reader| sessions::list_sessions(reader, None))
        .await
    {
        Ok(rows) => rows,
        Err(error) => return listing_failed(&error),
    };

    for row in rows {
        if let Err(failure) = revive(&state, &row, since).await {
            tracing::error!(session = %row.id, error = failure.message(), "cannot re-attach");
        }
    }
}

fn listing_failed(error: &anyhow::Error) {
    tracing::error!(%error, "cannot list the sessions to re-attach");
}

async fn revive(state: &SharedState, row: &SessionRow, since: u64) -> Result<(), Failure> {
    // A session being deleted is closed by its delete: no state is rewritten under it.
    if state.sessions.is_deleting(&row.id) {
        return Ok(());
    }

    let leftover = row.state == "starting" && row.updated_at < since;

    if leftover && !state.sessions.is_live(&row.id) {
        return stop_leftover(state, row).await;
    }

    let Some(socket) = candidate(row) else {
        return Ok(());
    };

    let listening = listens(socket).await;

    if in_turn(row) || listening {
        return state.sessions.revive(state, &row.id).await.map(drop);
    }

    // A sleeping session whose holder is gone stays asleep: the quota clock wakes it.
    if row.state == "sleeping" {
        return Ok(());
    }

    stored::set_stored(state, &row.id, SessionState::Idle, None).await?;
    resume_queue(state, &row.id).await
}

/// Stops the holder of a session an earlier run left `starting`, and puts it in `error`.
async fn stop_leftover(state: &SharedState, row: &SessionRow) -> Result<(), Failure> {
    if let Some(spawner) = &state.spawner {
        stop_holder(spawner.as_ref(), &row.id).await;
    }

    stored::set_stored(state, &row.id, SessionState::Error, Some(LEFT_STARTING))
        .await
        .map(drop)
}

/// A session whose holder is gone but whose prompts are queued: its task brings the agent up,
/// then sends them.
async fn resume_queue(state: &SharedState, id: &str) -> Result<(), Failure> {
    let seed = seed::load(state, id).await?;
    let waiting = (0..seed.items.len()).any(|index| queued(&seed.items, index).is_some());

    if waiting {
        state.sessions.kick(state, seed);
    }

    Ok(())
}
