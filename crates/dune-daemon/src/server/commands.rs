//! Command dispatch: each command becomes a `result` or an `error` event
//! for the requesting connection only.

use dune_proto::{Command, CommandFrame, Device, ErrorCode, ErrorData, Event, Reply, ResultData};
use dune_store::{StoreError, devices};

use super::SharedState;
use crate::agents::{engines, envs, init, manager, profiles, projects};
use crate::hub::now_ms;

pub(crate) const NOT_YET: &str = "this command is not available yet";

pub(crate) struct Failure {
    code: ErrorCode,
    message: String,
}

impl Failure {
    pub(crate) fn new(code: ErrorCode, message: &str) -> Failure {
        Failure {
            code,
            message: message.to_owned(),
        }
    }

    pub(crate) fn internal(err: &dyn std::fmt::Display) -> Failure {
        tracing::error!(error = %err, "command failed");

        Failure::new(ErrorCode::Internal, "internal error")
    }

    /// What the client is told.
    #[cfg(test)]
    pub(crate) fn code(&self) -> ErrorCode {
        self.code
    }

    pub(crate) fn message(&self) -> &str {
        &self.message
    }
}

/// Whether `command` may wait long (on an agent coming up, or going away): the connection runs it
/// off its loop and answers it by its id when it is done, so other commands and live events go on
/// meanwhile. Replies are matched by id, so they may arrive in any order.
pub(crate) fn waits(command: &Command) -> bool {
    matches!(
        command,
        Command::SessionStart { .. }
            | Command::SessionPrompt { .. }
            | Command::SessionSteer { .. }
            | Command::SessionStop { .. }
            | Command::SessionClose { .. }
            | Command::SessionDelete { .. }
            | Command::SessionMerge { .. }
            | Command::SessionTranscript { .. }
            | Command::PermissionAnswer { .. }
            | Command::EngineInstall { .. }
            | Command::EngineUpdate { .. }
            | Command::EngineRemove { .. }
            | Command::ProjectEnvBuild { .. }
            | Command::ProjectInit { .. }
    )
}

/// Runs one command and builds the event that answers it.
pub(crate) async fn handle(state: &SharedState, frame: CommandFrame) -> Event {
    let id = frame.id;

    match execute(state, frame.command).await {
        Ok(reply) => Event::Result(ResultData { id, reply }),
        Err(failure) => Event::Error(ErrorData {
            id: Some(id),
            code: failure.code,
            message: failure.message,
        }),
    }
}

async fn execute(state: &SharedState, command: Command) -> Result<Reply, Failure> {
    match command {
        Command::Ping => Ok(Reply::Pong),
        Command::DeviceList => list_devices(state).await,
        Command::DeviceRevoke { device_id } => revoke(state, device_id).await,
        Command::ProjectList => match &state.fixtures {
            Some(fixtures) => fixtures
                .reply(&command)
                .ok_or_else(|| Failure::new(ErrorCode::NotAvailable, NOT_YET)),
            None => projects::handle(state, command).await,
        },
        Command::ProjectCreate { .. } | Command::ProjectImport { .. } => {
            projects::handle(state, command).await
        }
        Command::TeamList { .. }
        | Command::ThreadList { .. }
        | Command::ThreadMessages { .. }
        | Command::InboxList
        | Command::WorkItemList { .. }
        | Command::MachineList => state
            .fixtures
            .as_ref()
            .and_then(|fixtures| fixtures.reply(&command))
            .ok_or_else(|| Failure::new(ErrorCode::NotAvailable, NOT_YET)),
        Command::EngineProfileAdd { .. } | Command::EngineProfileList => {
            profiles::handle(state, command).await
        }
        Command::EngineAvailable
        | Command::EngineInstall { .. }
        | Command::EngineUpdate { .. }
        | Command::EngineRemove { .. } => engines::handle(state, command).await,
        Command::SessionStart { .. }
        | Command::SessionPrompt { .. }
        | Command::SessionSteer { .. }
        | Command::SessionStop { .. }
        | Command::SessionClose { .. }
        | Command::SessionDelete { .. }
        | Command::SessionMerge { .. }
        | Command::SessionList { .. }
        | Command::SessionTranscript { .. }
        | Command::PermissionAnswer { .. } => match state.spawner {
            Some(_) => manager::handle(state, command).await,
            None => Err(projects::unavailable()),
        },
        Command::ProjectEnvBuild { project_id } => envs::handle_build(state, project_id).await,
        Command::ProjectInit { .. } => match state.spawner {
            Some(_) => init::handle(state, command).await,
            None => Err(projects::unavailable()),
        },
        Command::SessionSwitchProfile { .. }
        | Command::ProcessList { .. }
        | Command::UsageSubscribe { .. }
        | Command::UsageUnsubscribe { .. }
        | Command::UsageHistory { .. } => Err(Failure::new(ErrorCode::NotAvailable, NOT_YET)),
        Command::Unknown => Err(Failure::new(ErrorCode::UnknownCommand, "unknown command")),
    }
}

async fn list_devices(state: &SharedState) -> Result<Reply, Failure> {
    let rows = state
        .read(|reader| devices::list_devices(reader))
        .await
        .map_err(|err| Failure::internal(&err))?;

    let devices = rows
        .into_iter()
        .map(|row| Device {
            id: row.id,
            name: row.name,
            created_at: row.created_at,
            last_seen: row.last_seen,
        })
        .collect();

    Ok(Reply::DeviceList { devices })
}

async fn revoke(state: &SharedState, device_id: String) -> Result<Reply, Failure> {
    let id = device_id.clone();
    let revoked = state
        .store
        .write(move |tx| devices::revoke_device(tx, &id, now_ms()))
        .await;

    match revoked {
        Ok(()) => {}
        Err(StoreError::NotFound) => {
            return Err(Failure::new(ErrorCode::BadRequest, "unknown device"));
        }
        Err(err) => return Err(Failure::internal(&err)),
    }

    // The store change comes first: a connection registering concurrently
    // re-checks its token after registering, so it cannot slip through.
    let closed = state.connections.revoke(&device_id);

    tracing::info!(%device_id, closed, "device revoked");

    Ok(Reply::Ok)
}
