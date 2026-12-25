//! `engine.profile.add` and `engine.profile.list`, and the mapping from a profile to the engine
//! command and kind.

use dune_launcher::protocol::EngineKind as LaunchKind;
use dune_proto::model::session::{EngineKind, EngineProfile};
use dune_proto::{Command, ErrorCode, Reply};
use dune_store::StoreError;
use dune_store::profiles::{self, ProfileRow};

use crate::hub::now_ms;
use crate::server::{Failure, SharedState};

const CLAUDE: &str = "claude-code";
const CODEX: &str = "codex";
const ACP: &str = "acp-command";

/// A stored profile that cannot be used: its engine or command is not what `add` writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorruptProfile {
    name: String,
    why: String,
}

impl std::fmt::Display for CorruptProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "engine profile {} is corrupt: {}", self.name, self.why)
    }
}

impl std::error::Error for CorruptProfile {}

fn corrupt(profile: &ProfileRow, why: String) -> CorruptProfile {
    CorruptProfile {
        name: profile.name.clone(),
        why,
    }
}

/// The argv a holder runs for `profile`: `dune acp claude|codex`, or the stored command.
/// An unknown stored engine, or an `acp-command` whose command is missing, malformed or empty,
/// is a `CorruptProfile`.
pub fn engine_argv(profile: &ProfileRow) -> Result<Vec<String>, CorruptProfile> {
    let dune = |engine: &str| ["dune", "acp", engine].map(str::to_owned).to_vec();

    match profile.engine.as_str() {
        CLAUDE => Ok(dune("claude")),
        CODEX => Ok(dune("codex")),
        ACP => stored_command(profile),
        other => Err(corrupt(profile, format!("unknown engine {other:?}"))),
    }
}

fn stored_command(profile: &ProfileRow) -> Result<Vec<String>, CorruptProfile> {
    let json = profile
        .command
        .as_deref()
        .ok_or_else(|| corrupt(profile, "no command".to_owned()))?;
    let argv: Vec<String> = serde_json::from_str(json)
        .map_err(|error| corrupt(profile, format!("malformed command: {error}")))?;

    if argv.first().is_none_or(String::is_empty) {
        return Err(corrupt(profile, "empty command".to_owned()));
    }

    Ok(argv)
}

/// The launcher's engine kind, which picks the account variable. An unknown stored engine is a
/// `CorruptProfile`.
pub fn engine_kind(profile: &ProfileRow) -> Result<LaunchKind, CorruptProfile> {
    match profile.engine.as_str() {
        CLAUDE => Ok(LaunchKind::Claude),
        CODEX => Ok(LaunchKind::Codex),
        ACP => Ok(LaunchKind::Acp),
        other => Err(corrupt(profile, format!("unknown engine {other:?}"))),
    }
}

/// Handles the profile commands against the store.
pub(crate) async fn handle(state: &SharedState, command: Command) -> Result<Reply, Failure> {
    match command {
        Command::EngineProfileAdd {
            name,
            engine,
            account,
            model,
            command,
        } => add(state, name, engine, account, model, command).await,
        Command::EngineProfileList => list(state).await,
        other => {
            tracing::error!(?other, "a non-profile command reached the profile handler");

            Err(Failure::internal(&"misrouted command"))
        }
    }
}

async fn add(
    state: &SharedState,
    name: String,
    engine: EngineKind,
    account: String,
    model: Option<String>,
    command: Option<Vec<String>>,
) -> Result<Reply, Failure> {
    let engine = engine_name(engine)?;

    check(
        &name,
        &account,
        engine,
        model.as_deref(),
        command.as_deref(),
    )?;

    let row = ProfileRow {
        id: new_id().map_err(|error| Failure::internal(&error))?,
        name,
        engine: engine.to_owned(),
        account,
        model,
        command: command
            .map(|argv| serde_json::to_string(&argv))
            .transpose()
            .map_err(|error| Failure::internal(&error))?,
        created_at: now_ms(),
    };

    let stored = row.clone();
    let inserted = state
        .store
        .write(move |tx| profiles::insert_profile(tx, &stored))
        .await;

    match inserted {
        Ok(()) => Ok(Reply::EngineProfile {
            profile: wire(row)?,
        }),
        Err(StoreError::Conflict) => Err(Failure::new(
            ErrorCode::Conflict,
            "a profile with that name already exists",
        )),
        Err(error) => Err(Failure::internal(&error)),
    }
}

async fn list(state: &SharedState) -> Result<Reply, Failure> {
    let rows = state
        .read(profiles::list_profiles)
        .await
        .map_err(|error| Failure::internal(&error))?;

    let profiles = rows.into_iter().map(wire).collect::<Result<_, _>>()?;

    Ok(Reply::EngineProfileList { profiles })
}

fn engine_name(engine: EngineKind) -> Result<&'static str, Failure> {
    match engine {
        EngineKind::ClaudeCode => Ok(CLAUDE),
        EngineKind::Codex => Ok(CODEX),
        EngineKind::AcpCommand => Ok(ACP),
        EngineKind::Unknown => Err(bad("unknown engine")),
    }
}

const MAX_MODEL: usize = 128;
const MAX_ARGS: usize = 64;
const MAX_ARG: usize = 4096;

fn check(
    name: &str,
    account: &str,
    engine: &str,
    model: Option<&str>,
    command: Option<&[String]>,
) -> Result<(), Failure> {
    dune_launcher::policy::check_name("profile", name).map_err(|error| bad(&error.0))?;
    dune_launcher::policy::check_name("account", account).map_err(|error| bad(&error.0))?;

    if model.is_some_and(|model| model.len() > MAX_MODEL) {
        return Err(bad("the model is longer than 128 bytes"));
    }

    match (engine == ACP, command) {
        (true, None) => Err(bad("an acp-command profile needs a non-empty command")),
        (true, Some(argv)) => check_command(argv),
        (false, Some(_)) => Err(bad("only an acp-command profile takes a command")),
        (false, None) => Ok(()),
    }
}

fn check_command(argv: &[String]) -> Result<(), Failure> {
    if argv.first().is_none_or(String::is_empty) {
        return Err(bad("an acp-command profile needs a non-empty command"));
    }

    if argv.len() > MAX_ARGS {
        return Err(bad("the command has more than 64 elements"));
    }

    if argv.iter().any(|arg| arg.len() > MAX_ARG) {
        return Err(bad("a command element is longer than 4096 bytes"));
    }

    if argv.iter().any(|arg| arg.contains('\0')) {
        return Err(bad("a command element contains a NUL byte"));
    }

    Ok(())
}

fn bad(message: &str) -> Failure {
    Failure::new(ErrorCode::BadRequest, message)
}

/// The wire engine kind of a stored profile; an unknown stored engine is a `CorruptProfile`.
fn proto_kind(row: &ProfileRow) -> Result<EngineKind, CorruptProfile> {
    match row.engine.as_str() {
        CLAUDE => Ok(EngineKind::ClaudeCode),
        CODEX => Ok(EngineKind::Codex),
        ACP => Ok(EngineKind::AcpCommand),
        other => Err(corrupt(row, format!("unknown engine {other:?}"))),
    }
}

/// A stored row as the wire profile; a corrupt row is an internal failure, logged with its reason.
fn wire(row: ProfileRow) -> Result<EngineProfile, Failure> {
    let corrupt_row = |error: CorruptProfile| Failure::internal(&error);
    let engine = proto_kind(&row).map_err(corrupt_row)?;

    let command = match engine {
        EngineKind::AcpCommand => Some(engine_argv(&row).map_err(corrupt_row)?),
        _ => None,
    };

    Ok(EngineProfile {
        id: row.id,
        name: row.name,
        engine,
        account: row.account,
        model: row.model,
        command,
    })
}

/// `e_` and 16 hex digits.
fn new_id() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 8];

    getrandom::fill(&mut bytes)?;

    Ok(bytes.iter().fold(String::from("e_"), |mut id, byte| {
        id.push_str(&format!("{byte:02x}"));
        id
    }))
}
