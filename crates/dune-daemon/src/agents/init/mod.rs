//! `/init`: a coordinator session sets a project up in dune, then specialist sessions (architect,
//! designer, quality, security, developer) each study it from their own discipline and write
//! down its rules. The coordinator merges their work and finishes.

pub mod briefs;
mod finish;
mod locks;
mod pipeline;
mod progress;
mod runs;
mod service;
pub mod specialists;
mod workers;

use std::collections::BTreeMap;
use std::sync::Arc;

use dune_proto::model::init::InitPhase;
use dune_proto::model::session::WorkMode;
use dune_proto::{Command, ErrorCode, Reply};
use dune_store::init_runs::{self, InitRunRow};
use dune_store::{StoreError, profiles, projects};

pub(crate) use self::locks::InitLocks;
pub(crate) use self::service::InitService;
pub use self::specialists::{CATALOG, DEFAULT_ROLES, MAX_SPECIALISTS, parse_specialists};
use super::ids::new_id;
use super::projects::unavailable;
use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

/// The title of the coordinator's session.
const TITLE: &str = "/init";

fn bad(message: &str) -> Failure {
    Failure::new(ErrorCode::BadRequest, message)
}

/// `project.init`.
pub(crate) async fn handle(state: &SharedState, command: Command) -> Result<Reply, Failure> {
    let Command::ProjectInit {
        project_id,
        profile_id,
        role_profiles,
    } = command
    else {
        return Err(Failure::new(
            ErrorCode::NotAvailable,
            crate::server::NOT_YET,
        ));
    };

    let (run_id, coordinator_session) = start_run(
        state,
        &project_id,
        &profile_id,
        role_profiles.unwrap_or_default(),
    )
    .await?;

    Ok(Reply::Init {
        run_id,
        coordinator_session,
    })
}

/// Starts a run in the background, for `project.create` and `project.import`. A failed start is
/// logged, and does not fail the create.
pub(crate) fn start_in_background(state: &SharedState, project_id: String, profile_id: String) {
    let state = Arc::clone(state);

    tokio::spawn(async move {
        let started = start_run(&state, &project_id, &profile_id, BTreeMap::new()).await;

        if let Err(failure) = started {
            tracing::error!(project = %project_id, error = %failure.message(), "cannot start /init");
        }
    });
}

/// Checks the request, starts the coordinator's session and stores the run. Returns the run id and
/// the coordinator's session.
async fn start_run(
    state: &SharedState,
    project_id: &str,
    profile_id: &str,
    overrides: BTreeMap<String, String>,
) -> Result<(String, String), Failure> {
    if state.spawner.is_none() {
        return Err(unavailable());
    }

    let role_profiles = resolve(state, project_id, profile_id, overrides).await?;
    let _starting = state.init.begin(project_id).ok_or_else(conflict)?;

    if active(state, project_id).await? {
        return Err(conflict());
    }

    let coordinator = start_coordinator(state, project_id, profile_id).await?;
    let now = now_ms();
    let row = InitRunRow {
        id: new_id("i_").map_err(|error| Failure::internal(&error))?,
        project_id: project_id.to_owned(),
        coordinator_session: coordinator.clone(),
        phase: runs::name(InitPhase::Coordinating),
        specialists: "[]".to_owned(),
        role_profiles: serde_json::to_string(&role_profiles).unwrap_or_default(),
        note: String::new(),
        created_at: now,
        updated_at: now,
    };

    let run_id = row.id.clone();
    let stored = row.clone();
    let inserted = state
        .store
        .write(move |tx| init_runs::insert_run(tx, &stored))
        .await;

    if let Err(error) = inserted {
        // The run is not there: neither is the session that was to be its coordinator.
        let _ = super::delete::delete(state, &coordinator).await;

        return Err(match error {
            StoreError::Conflict => conflict(),
            other => Failure::internal(&other),
        });
    }

    runs::announce(state, &runs::Run::from_row(&row));

    // The coordinator may have ended its turn already: nothing else would look at the run.
    state.init.track(&run_id);

    let looking = Arc::clone(state);
    let id = run_id.clone();

    tokio::spawn(async move { pipeline::reconcile(&looking, &id).await });

    Ok((run_id, coordinator))
}

fn conflict() -> Failure {
    Failure::new(
        ErrorCode::Conflict,
        "an /init is already running for this project",
    )
}

async fn active(state: &SharedState, project: &str) -> Result<bool, Failure> {
    let project = project.to_owned();
    let found = state
        .read(move |reader| init_runs::active_for_project(reader, &project))
        .await
        .map_err(|error| Failure::internal(&error))?;

    Ok(found.is_some())
}

/// The profile of every catalog role: the request's own, else `profile_id`. An unknown project,
/// profile or role is a bad request.
async fn resolve(
    state: &SharedState,
    project_id: &str,
    profile_id: &str,
    overrides: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, Failure> {
    if let Some(role) = overrides
        .keys()
        .find(|role| !CATALOG.contains(&role.as_str()))
    {
        return Err(bad(&format!("unknown role {role:?}")));
    }

    let mut wanted: Vec<String> = overrides.values().cloned().collect();
    let project = project_id.to_owned();

    wanted.push(profile_id.to_owned());

    let (project, found) = state
        .read(move |reader| {
            let mut found = Vec::new();

            for id in &wanted {
                found.push(profiles::get_profile(reader, id)?.is_some());
            }

            Ok((projects::get_project(reader, &project)?, found))
        })
        .await
        .map_err(|error| Failure::internal(&error))?;

    if project.is_none() {
        return Err(bad("unknown project"));
    }

    if found.contains(&false) {
        return Err(bad("unknown engine profile"));
    }

    Ok(CATALOG
        .iter()
        .map(|role| {
            let profile = overrides.get(*role).map_or(profile_id, String::as_str);

            ((*role).to_owned(), profile.to_owned())
        })
        .collect())
}

/// The coordinator's session: a worktree session on the project's current branch.
async fn start_coordinator(
    state: &SharedState,
    project_id: &str,
    profile_id: &str,
) -> Result<String, Failure> {
    let command = Command::SessionStart {
        profile_id: profile_id.to_owned(),
        project_id: Some(project_id.to_owned()),
        title: Some(TITLE.to_owned()),
        prompt: Some(briefs::COORDINATOR.to_owned()),
        mode: Some(WorkMode::Worktree),
        base: None,
    };

    match super::manager::handle(state, command).await? {
        Reply::Session { session } => Ok(session.id),
        _ => Err(Failure::internal(
            &"the coordinator's start gave no session",
        )),
    }
}
