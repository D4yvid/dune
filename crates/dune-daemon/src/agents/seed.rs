//! Sessions in the store: creating one, loading one for its task, and answering for sessions
//! without a task.

use dune_proto::model::session::{EngineKind, SessionState, WorkMode};
use dune_proto::model::transcript::SessionItem;
use dune_proto::{ErrorCode, Event};
use dune_store::profiles::{self, ProfileRow};
use dune_store::sessions::{self, SessionRow};
use dune_store::{chunks, projects};
use serde_json::Value;

use super::ids::new_id;
use super::manager::bad;
use super::profiles::{CorruptProfile, engine_argv, engine_kind, proto_kind};
use super::report::{state_name, wire};
use super::session::Seed;
use super::worktree::{place, unplace};
use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

const TITLE_CHARS: usize = 60;
const UNTITLED: &str = "New session";

/// A corrupt profile, as the client sees it: the reason, not a hidden internal error.
pub(super) fn corrupt(error: CorruptProfile) -> Failure {
    tracing::error!(%error, "a session uses a corrupt profile");

    Failure::new(ErrorCode::Internal, &error.to_string())
}

/// The wire engine of a profile a session can run on; a corrupt one is refused.
fn usable(profile: &ProfileRow) -> Result<EngineKind, Failure> {
    engine_argv(profile).map_err(corrupt)?;
    engine_kind(profile).map_err(corrupt)?;

    proto_kind(profile).map_err(corrupt)
}

pub(super) fn internal(error: anyhow::Error) -> Failure {
    Failure::internal(&error)
}

/// The given title, else the first line of the prompt (up to 60 characters), else `New session`.
fn title_of(title: Option<String>, prompt: Option<&str>) -> String {
    if let Some(title) = title.filter(|title| !title.trim().is_empty()) {
        return title.trim().to_owned();
    }

    prompt
        .and_then(|prompt| prompt.lines().map(str::trim).find(|line| !line.is_empty()))
        .map_or_else(
            || UNTITLED.to_owned(),
            |line| line.chars().take(TITLE_CHARS).collect(),
        )
}

/// What `session.start` asks for.
pub(super) struct Wanted {
    pub profile_id: String,
    pub project_id: Option<String>,
    pub title: Option<String>,
    pub mode: Option<WorkMode>,
    pub base: Option<String>,
}

/// Creates the session row (`starting`) for `session.start`. An unknown profile or project (a
/// project still being made counts as unknown) is a bad request; nothing is stored then. A
/// worktree session's worktree is made first, and removed again when the row cannot be stored.
pub(super) async fn create(
    state: &SharedState,
    wanted: Wanted,
    prompt: Option<&str>,
) -> Result<Seed, Failure> {
    let Wanted {
        profile_id,
        project_id,
        title,
        mode,
        base,
    } = wanted;

    let wanted = project_id.clone();
    let (profile, project) = state
        .read(move |reader| {
            let profile = profiles::get_profile(reader, &profile_id)?;
            let project = match wanted {
                Some(id) => projects::get_project(reader, &id)?,
                None => None,
            };

            Ok((profile, project))
        })
        .await
        .map_err(internal)?;

    let profile = profile.ok_or_else(|| bad("unknown engine profile"))?;

    if project_id.is_some() && project.is_none() {
        return Err(bad("unknown project"));
    }

    let engine = usable(&profile)?;
    let id = new_id("s_").map_err(|error| Failure::internal(&error))?;
    let placement = place(state, &id, project.as_ref(), mode, base).await?;
    let now = now_ms();
    let row = SessionRow {
        id,
        project_id,
        profile_id: profile.id.clone(),
        title: title_of(title, prompt),
        state: state_name(SessionState::Starting).to_owned(),
        error: None,
        acp_session_id: None,
        resume_token: None,
        holder_socket: None,
        last_applied_seq: 0,
        created_at: now,
        updated_at: now,
        mode: placement.mode().into(),
        workdir: placement.workdir.clone(),
        branch: placement.branch.clone(),
        base_branch: placement.base.clone(),
        mcp_token_hash: None,
        cut: false,
    };

    let stored = row.clone();
    let inserted = state
        .store
        .write(move |tx| sessions::insert_session(tx, &stored))
        .await;

    if let Err(error) = inserted {
        unplace(state, &row.id, &placement).await;

        return Err(Failure::internal(&error));
    }

    announce(state, &row, engine);

    Ok(Seed {
        row,
        profile,
        engine,
        project,
        items: Vec::new(),
        live: false,
        instruct: false,
        notice: placement.notice,
    })
}

/// A stored session with its profile, project and transcript, for a new task.
pub(super) async fn load(state: &SharedState, id: &str) -> Result<Seed, Failure> {
    let id = id.to_owned();
    let found = state
        .read(move |reader| {
            let Some(row) = sessions::get_session(reader, &id)? else {
                return Ok(None);
            };

            let profile = profiles::get_profile(reader, &row.profile_id)?;
            let project = match row.project_id.as_deref() {
                Some(project) => projects::get_project(reader, project)?,
                None => None,
            };

            let (items, _) = chunks::load_transcript(reader, &row.id)?;

            Ok(Some((row, profile, project, items)))
        })
        .await
        .map_err(internal)?;

    let (row, profile, project, items) = found.ok_or_else(|| bad("unknown session"))?;
    let profile = profile.ok_or_else(|| Failure::internal(&"a session's profile is gone"))?;

    if row.project_id.is_some() && project.is_none() {
        return Err(bad("the session's project is gone"));
    }

    Ok(Seed {
        engine: usable(&profile)?,
        items: decode(items)?,
        row,
        profile,
        project,
        live: false,
        instruct: false,
        notice: None,
    })
}

/// Stored items as transcript items. One that does not decode refuses the whole transcript:
/// saving it back would lose it.
pub(super) fn decode(items: Vec<Value>) -> Result<Vec<SessionItem>, Failure> {
    items
        .into_iter()
        .map(serde_json::from_value)
        .collect::<Result<_, _>>()
        .map_err(|error| Failure::internal(&error))
}

pub(super) fn announce(state: &SharedState, row: &SessionRow, engine: EngineKind) {
    if let Err(error) = state.hub.publish(Event::SessionUpdated(wire(row, engine))) {
        tracing::error!(%error, "cannot publish a session update");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_comes_from_the_request_or_the_first_prompt_line() {
        assert_eq!(title_of(Some(" Fix it ".into()), Some("x")), "Fix it");
        assert_eq!(title_of(Some("  ".into()), Some("\n hi \nmore")), "hi");
        assert_eq!(title_of(None, Some(&"é".repeat(70))), "é".repeat(60));
        assert_eq!(title_of(None, None), "New session");
    }
}
