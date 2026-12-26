//! Answering for sessions without a task, from the store: the transcript, state changes and
//! the list.

use dune_proto::Reply;
use dune_proto::model::session::{EngineKind, SessionState};
use dune_store::sessions::{self, SessionRow};
use dune_store::{chunks, profiles};

use super::manager::bad;
use super::profiles::proto_kind;
use super::report::{page, state_name, wire};
use super::seed::{announce, corrupt, decode, internal};
use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

/// A stored session and its engine, or a bad request when there is no such session.
pub(super) async fn stored(
    state: &SharedState,
    id: &str,
) -> Result<(SessionRow, EngineKind), Failure> {
    let id = id.to_owned();
    let found = state
        .read(move |reader| {
            let Some(row) = sessions::get_session(reader, &id)? else {
                return Ok(None);
            };

            let profile = profiles::get_profile(reader, &row.profile_id)?;

            Ok(Some((row, profile)))
        })
        .await
        .map_err(internal)?;

    let (row, profile) = found.ok_or_else(|| bad("unknown session"))?;
    let profile = profile.ok_or_else(|| Failure::internal(&"a session's profile is gone"))?;

    Ok((row, proto_kind(&profile).map_err(corrupt)?))
}

/// `session.transcript` for a session without a task: from the store.
pub(super) async fn stored_transcript(
    state: &SharedState,
    id: &str,
    from: u32,
    limit: u32,
) -> Result<Reply, Failure> {
    stored(state, id).await?;

    let id = id.to_owned();
    let (items, _) = state
        .read(move |reader| chunks::load_transcript(reader, &id))
        .await
        .map_err(internal)?;

    Ok(page(&decode(items)?, from, limit))
}

/// Puts a session without a task in `target` with `error` and announces it.
pub(super) async fn set_stored(
    state: &SharedState,
    id: &str,
    target: SessionState,
    error: Option<&str>,
) -> Result<Reply, Failure> {
    let (mut row, engine) = stored(state, id).await?;
    let name = state_name(target);

    let error = error.map(str::to_owned);

    if row.state != name || row.error != error {
        row.state = name.to_owned();
        row.error.clone_from(&error);
        row.updated_at = now_ms();

        let (id, now) = (row.id.clone(), row.updated_at);

        state
            .store
            .write(move |tx| sessions::set_state(tx, &id, name, error.as_deref(), now))
            .await
            .map_err(|error| Failure::internal(&error))?;

        announce(state, &row, engine);
    }

    Ok(Reply::Session {
        session: wire(&row, engine),
    })
}

/// `session.list`: every session of one project, or all of them, newest first.
pub(super) async fn list(state: &SharedState, project: Option<String>) -> Result<Reply, Failure> {
    let (rows, profiles) = state
        .read(move |reader| {
            Ok((
                sessions::list_sessions(reader, project.as_deref())?,
                profiles::list_profiles(reader)?,
            ))
        })
        .await
        .map_err(internal)?;

    let sessions = rows
        .iter()
        .map(|row| {
            let profile = profiles.iter().find(|profile| profile.id == row.profile_id);
            let profile =
                profile.ok_or_else(|| Failure::internal(&"a session's profile is gone"))?;

            let mut session = wire(row, proto_kind(profile).map_err(corrupt)?);

            // A session without a task shows the sleep its account has.
            if session.state == SessionState::Sleeping {
                session.sleep_until = state.quota.sleeping(&profile.engine, &profile.account);
            }

            Ok(session)
        })
        .collect::<Result<_, Failure>>()?;

    Ok(Reply::SessionList { sessions })
}
