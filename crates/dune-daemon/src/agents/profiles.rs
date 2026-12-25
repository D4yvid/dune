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

/// The argv a holder runs for `profile`: `dune acp claude|codex`, or the stored command.
pub fn engine_argv(profile: &ProfileRow) -> Vec<String> {
    let dune = |engine: &str| ["dune", "acp", engine].map(str::to_owned).to_vec();

    match profile.engine.as_str() {
        CLAUDE => dune("claude"),
        CODEX => dune("codex"),
        _ => profile
            .command
            .as_deref()
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default(),
    }
}

/// The launcher's engine kind, which picks the account variable.
pub fn engine_kind(profile: &ProfileRow) -> LaunchKind {
    match profile.engine.as_str() {
        CLAUDE => LaunchKind::Claude,
        CODEX => LaunchKind::Codex,
        _ => LaunchKind::Acp,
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
        _ => list(state).await,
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

    check(&name, &account, engine, command.as_deref())?;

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

fn check(
    name: &str,
    account: &str,
    engine: &str,
    command: Option<&[String]>,
) -> Result<(), Failure> {
    dune_launcher::policy::check_name("profile", name).map_err(|error| bad(&error.0))?;
    dune_launcher::policy::check_name("account", account).map_err(|error| bad(&error.0))?;

    let runnable = command.is_some_and(|argv| argv.first().is_some_and(|first| !first.is_empty()));

    match (engine == ACP, command.is_some()) {
        (true, _) if !runnable => Err(bad("an acp-command profile needs a non-empty command")),
        (false, true) => Err(bad("only an acp-command profile takes a command")),
        _ => Ok(()),
    }
}

fn bad(message: &str) -> Failure {
    Failure::new(ErrorCode::BadRequest, message)
}

fn wire(row: ProfileRow) -> Result<EngineProfile, Failure> {
    let engine = match row.engine.as_str() {
        CLAUDE => EngineKind::ClaudeCode,
        CODEX => EngineKind::Codex,
        _ => EngineKind::AcpCommand,
    };
    let command = row
        .command
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|error| Failure::internal(&error))?;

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
