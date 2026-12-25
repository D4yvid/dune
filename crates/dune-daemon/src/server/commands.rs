//! Command dispatch: each command becomes a `result` or an `error` event
//! for the requesting connection only.

use dune_proto::{Command, CommandFrame, Device, ErrorCode, ErrorData, Event, Reply, ResultData};
use dune_store::{StoreError, devices};

use super::SharedState;
use crate::hub::now_ms;

struct Failure {
    code: ErrorCode,
    message: String,
}

impl Failure {
    fn new(code: ErrorCode, message: &str) -> Failure {
        Failure {
            code,
            message: message.to_owned(),
        }
    }

    fn internal(err: &dyn std::fmt::Display) -> Failure {
        tracing::error!(error = %err, "command failed");

        Failure::new(ErrorCode::Internal, "internal error")
    }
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
        Command::ProjectList
        | Command::TeamList { .. }
        | Command::ThreadList { .. }
        | Command::ThreadMessages { .. }
        | Command::InboxList
        | Command::WorkItemList { .. }
        | Command::MachineList => state
            .fixtures
            .as_ref()
            .and_then(|fixtures| fixtures.reply(&command))
            .ok_or_else(|| {
                Failure::new(ErrorCode::NotAvailable, "this command is not available yet")
            }),
        Command::ProjectCreate { .. }
        | Command::ProjectImport { .. }
        | Command::EngineProfileAdd { .. }
        | Command::EngineProfileList
        | Command::SessionStart { .. }
        | Command::SessionPrompt { .. }
        | Command::SessionSteer { .. }
        | Command::SessionStop { .. }
        | Command::SessionClose { .. }
        | Command::SessionList { .. }
        | Command::SessionTranscript { .. }
        | Command::PermissionAnswer { .. } => Err(Failure::new(
            ErrorCode::NotAvailable,
            "this command is not available yet",
        )),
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
