//! `project.create`, `project.import` and `project.list` over the spawner and the store.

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
        Command::ProjectCreate { name } => {
            let spawner = spawner(state)?;
            let path = spawner.create_project(&name).await.map_err(spawn_failure)?;

            register(state, name, &path).await
        }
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
    let spawner = spawner(state)?;

    let found = match (path, url) {
        (Some(path), None) => {
            dune_launcher::policy::check_name("project", &name)
                .map_err(|error| Failure::new(ErrorCode::BadRequest, &error.0))?;

            spawner.import_project(Path::new(&path)).await
        }
        (None, Some(url)) => spawner.clone_project(&name, &url).await,
        _ => {
            return Err(Failure::new(
                ErrorCode::BadRequest,
                "give exactly one of path and url",
            ));
        }
    };

    register(state, name, &found.map_err(spawn_failure)?).await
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

fn spawn_failure(error: SpawnError) -> Failure {
    if matches!(error, SpawnError::Internal(_)) {
        tracing::error!(%error, "spawner failed");
    }

    Failure::new(error.code(), &error.to_string())
}

async fn register(state: &SharedState, name: String, path: &Path) -> Result<Reply, Failure> {
    let row = projects::ProjectRow {
        id: new_id().map_err(|error| Failure::internal(&error))?,
        name,
        path: path.display().to_string(),
        created_at: now_ms(),
        settings: "{}".to_owned(),
    };

    let stored = row.clone();
    let inserted = state
        .store
        .write(move |tx| projects::insert_project(tx, &stored))
        .await;

    match inserted {
        Ok(()) => Ok(Reply::Project {
            project: wire(row, 0, 0),
        }),
        Err(StoreError::Conflict) => Err(Failure::new(
            ErrorCode::Conflict,
            "a project with that name or folder already exists",
        )),
        Err(error) => Err(Failure::internal(&error)),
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
    let sessions = sessions::list_sessions(reader, None)?;
    let count = |project: &str, state: &str| {
        let matching = sessions
            .iter()
            .filter(|row| row.project_id.as_deref() == Some(project) && row.state == state)
            .count();

        u32::try_from(matching).unwrap_or(u32::MAX)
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
mod tests {
    use dune_store::{Store, profiles};

    use super::*;

    fn session(id: &str, project: &str, state: &str) -> sessions::SessionRow {
        sessions::SessionRow {
            id: id.to_owned(),
            project_id: Some(project.to_owned()),
            profile_id: "e1".to_owned(),
            title: String::new(),
            state: state.to_owned(),
            error: None,
            acp_session_id: None,
            resume_token: None,
            holder_socket: None,
            last_applied_seq: 0,
            created_at: 1,
            updated_at: 1,
        }
    }

    #[tokio::test]
    async fn the_list_counts_working_and_waiting_sessions_per_project() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("dune.db")).unwrap();

        store
            .write(|tx| {
                for name in ["a", "b"] {
                    let row = projects::ProjectRow {
                        id: format!("p_{name}"),
                        name: name.to_owned(),
                        path: format!("/work/{name}"),
                        created_at: 1,
                        settings: "{}".to_owned(),
                    };

                    projects::insert_project(tx, &row)?;
                }

                profiles::insert_profile(
                    tx,
                    &profiles::ProfileRow {
                        id: "e1".to_owned(),
                        name: "claude".to_owned(),
                        engine: "claude".to_owned(),
                        account: "main".to_owned(),
                        model: None,
                        command: None,
                        created_at: 1,
                    },
                )?;

                for (id, project, state) in [
                    ("s1", "p_a", "working"),
                    ("s2", "p_a", "working"),
                    ("s3", "p_a", "waiting_owner"),
                    ("s4", "p_a", "idle"),
                    ("s5", "p_b", "working"),
                ] {
                    sessions::insert_session(tx, &session(id, project, state))?;
                }

                Ok(())
            })
            .await
            .unwrap();

        let reader = store.reader().unwrap();
        let listed = with_counts(&reader).unwrap();
        let counts: Vec<(&str, u32, u32)> = listed
            .iter()
            .map(|p| (p.name.as_str(), p.agents_working, p.pending_for_owner))
            .collect();

        assert_eq!(counts, [("a", 2, 1), ("b", 1, 0)]);
    }
}
