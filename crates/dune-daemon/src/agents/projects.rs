//! `project.create`, `project.import` and `project.list` over the spawner and the store.

use std::collections::HashMap;
use std::path::Path;

use dune_proto::model::project::Project;
use dune_proto::{Command, ErrorCode, Reply};
use dune_store::{Reader, StoreError, projects, sessions};

use super::{SpawnError, Spawner};
use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

const NO_AGENTS: &str = "agents need the launcher (see docs/install/docker.md)";

/// Handles the project commands that touch the filesystem or the store.
pub(crate) async fn handle(state: &SharedState, command: Command) -> Result<Reply, Failure> {
    match command {
        Command::ProjectCreate { name } => provision(state, name, Source::Create).await,
        Command::ProjectImport { name, path, url } => import(state, name, path, url).await,
        _ => list(state).await,
    }
}

/// `project.import` takes exactly one of `path` and `url`.
async fn import(
    state: &SharedState,
    name: String,
    path: Option<String>,
    url: Option<String>,
) -> Result<Reply, Failure> {
    match (path, url) {
        (Some(path), None) => {
            check_project_name(&name)?;

            let found = spawner(state)?.import_project(Path::new(&path)).await;
            let path = found.map_err(|error| spawn_failure(state, error))?;
            let row = insert_row(state, name, path.display().to_string()).await?;

            Ok(Reply::Project {
                project: wire(row, 0, 0),
            })
        }
        (None, Some(url)) => provision(state, name, Source::Clone(&url)).await,
        _ => Err(Failure::new(
            ErrorCode::BadRequest,
            "give exactly one of path and url",
        )),
    }
}

/// How a new project folder comes to be.
enum Source<'a> {
    Create,
    Clone(&'a str),
}

/// Reserves the name in the store, then makes the folder, then records its path. A failure at
/// any step releases the name again, so a failed create never leaves a row behind.
async fn provision(
    state: &SharedState,
    name: String,
    source: Source<'_>,
) -> Result<Reply, Failure> {
    let spawner = spawner(state)?;

    check_project_name(&name)?;

    let row = insert_row(state, name.clone(), String::new()).await?;
    let made = match source {
        Source::Create => spawner.create_project(&name).await,
        Source::Clone(url) => spawner.clone_project(&name, url).await,
    };

    let failure = match made {
        Ok(path) => match set_path(state, &row.id, &path).await {
            Ok(()) => {
                return Ok(Reply::Project {
                    project: wire(row, 0, 0),
                });
            }
            Err(failure) => failure,
        },
        Err(SpawnError::Conflict(message)) => spawn_failure(
            state,
            SpawnError::Conflict(format!(
                "{message}; the folder exists on disk but is not registered, \
                 use project.import with its path"
            )),
        ),
        Err(error) => spawn_failure(state, error),
    };

    release(state, &row.id).await;

    Err(failure)
}

fn check_project_name(name: &str) -> Result<(), Failure> {
    dune_launcher::policy::check_name("project", name)
        .map_err(|error| Failure::new(ErrorCode::BadRequest, &error.0))
}

fn spawner(state: &SharedState) -> Result<&dyn Spawner, Failure> {
    state
        .spawner
        .as_deref()
        .ok_or_else(|| Failure::new(ErrorCode::NotAvailable, NO_AGENTS))
}

/// The error an agent command gives when no spawner is configured.
pub(crate) fn unavailable() -> Failure {
    Failure::new(ErrorCode::NotAvailable, NO_AGENTS)
}

/// How much of a spawner's message a client sees.
const CLIENT_MESSAGE_BYTES: usize = 512;

/// A spawner's message as shown to the client: the projects root hidden, cut to
/// [`CLIENT_MESSAGE_BYTES`] on a char boundary.
fn client_message(message: &str, root: Option<&Path>) -> String {
    let mut shown = match root {
        Some(root) => message.replace(&root.display().to_string(), "<projects>"),
        None => message.to_owned(),
    };

    if shown.len() > CLIENT_MESSAGE_BYTES {
        let mut end = CLIENT_MESSAGE_BYTES;

        while !shown.is_char_boundary(end) {
            end -= 1;
        }

        shown.truncate(end);
    }

    shown
}

/// Unlike [`Failure::internal`], which hides the cause, this gives the client the spawner's
/// message (the server has one owner, who needs git's stderr), capped and without the root path.
/// The full message goes to the log.
fn spawn_failure(state: &SharedState, error: SpawnError) -> Failure {
    if matches!(error, SpawnError::Internal(_)) {
        tracing::error!(%error, "spawner failed");
    }

    let root = state.spawner.as_deref().and_then(Spawner::projects_root);

    Failure::new(error.code(), &client_message(&error.to_string(), root))
}

/// Inserts a project; a taken name or path is a `conflict`.
async fn insert_row(
    state: &SharedState,
    name: String,
    path: String,
) -> Result<projects::ProjectRow, Failure> {
    let id = new_id().map_err(|error| Failure::internal(&error))?;
    let row = projects::ProjectRow {
        // A reservation has no folder yet; the id keeps its placeholder unique.
        path: if path.is_empty() {
            format!("pending:{id}")
        } else {
            path
        },
        id,
        name,
        created_at: now_ms(),
        settings: "{}".to_owned(),
    };

    let stored = row.clone();
    let inserted = state
        .store
        .write(move |tx| projects::insert_project(tx, &stored))
        .await;

    match inserted {
        Ok(()) => Ok(row),
        Err(StoreError::Conflict) => Err(Failure::new(
            ErrorCode::Conflict,
            "a project with that name or folder already exists",
        )),
        Err(error) => Err(Failure::internal(&error)),
    }
}

async fn set_path(state: &SharedState, id: &str, path: &Path) -> Result<(), Failure> {
    let (id, path) = (id.to_owned(), path.display().to_string());
    let set = state
        .store
        .write(move |tx| projects::set_project_path(tx, &id, &path))
        .await;

    match set {
        Ok(()) => Ok(()),
        Err(StoreError::Conflict) => Err(Failure::new(
            ErrorCode::Conflict,
            "another project already uses that folder",
        )),
        Err(error) => Err(Failure::internal(&error)),
    }
}

/// Frees a reserved name after a failure.
async fn release(state: &SharedState, id: &str) {
    let id = id.to_owned();
    let deleted = state
        .store
        .write(move |tx| projects::delete_project(tx, &id))
        .await;

    if let Err(error) = deleted {
        tracing::error!(%error, "cannot release a reserved project name");
    }
}

/// `p_` and 16 hex digits.
fn new_id() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 8];

    getrandom::fill(&mut bytes)?;

    Ok(bytes.iter().fold(String::from("p_"), |mut id, byte| {
        id.push_str(&format!("{byte:02x}"));
        id
    }))
}

fn wire(row: projects::ProjectRow, working: u32, waiting: u32) -> Project {
    Project {
        id: row.id,
        name: row.name,
        icon: None,
        pending_for_owner: waiting,
        agents_working: working,
    }
}

async fn list(state: &SharedState) -> Result<Reply, Failure> {
    let projects = state
        .read(with_counts)
        .await
        .map_err(|error| Failure::internal(&error))?;

    Ok(Reply::ProjectList { projects })
}

/// Every project, with its sessions in state `working` and `waiting_owner` counted.
fn with_counts(reader: &Reader) -> Result<Vec<Project>, StoreError> {
    let counts: HashMap<(String, String), u64> = sessions::count_by_project_and_state(reader)?
        .into_iter()
        .map(|(project, state, count)| ((project, state), count))
        .collect();

    let count = |project: &str, state: &str| {
        let found = counts
            .get(&(project.to_owned(), state.to_owned()))
            .copied()
            .unwrap_or(0);

        u32::try_from(found).unwrap_or(u32::MAX)
    };

    Ok(projects::list_projects(reader)?
        .into_iter()
        .map(|row| {
            let (working, waiting) = (count(&row.id, "working"), count(&row.id, "waiting_owner"));

            wire(row, working, waiting)
        })
        .collect())
}

#[cfg(test)]
mod tests;
