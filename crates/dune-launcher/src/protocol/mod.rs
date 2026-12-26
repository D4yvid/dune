//! The launcher wire format: JSON lines, one request and one reply per connection.
//!
//! A request is `{"v":1,"op":…}`; unknown fields are ignored and a newer `v` is refused with a
//! readable message (core spec §7.9). A reply is `{"ok":true,…}` or
//! `{"ok":false,"error":"<code>","message":"…"}`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

mod reply;

pub use reply::{ErrorCode, MergeOutcome, Reply};

/// The protocol version this launcher speaks.
pub const LAUNCHER_PROTOCOL: u64 = 1;

/// One request, tagged by `op`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    SpawnHolder(SpawnHolder),
    CreateProject {
        name: String,
    },
    CloneProject {
        name: String,
        url: String,
    },
    ImportProject {
        path: PathBuf,
    },
    /// Stop the holder of `session` (its whole process group), for a holder that no longer
    /// answers its socket. With `remove` (a closed session), its session dir (`hold.log`
    /// included) goes too; its scratch dir stays, since a closed session can be reopened.
    KillHolder {
        session: String,
        #[serde(default)]
        remove: bool,
    },
    /// Make the worktree of `session` in `project` on the branch `dune/<session>`, from `base`.
    CreateWorktree {
        project: String,
        session: String,
        base: String,
    },
    /// Merge `dune/<session>` into `base`. `into` names a worktree session whose branch is
    /// `base` (only `/init` sets it).
    MergeWorktree {
        project: String,
        session: String,
        base: String,
        #[serde(default)]
        into: Option<String>,
    },
    /// Stop the holder of `session` and remove its folders; for a worktree session
    /// (`worktree_base` set, to its base) its worktree too, and its branch when merged.
    DeleteSession {
        session: String,
        #[serde(default)]
        project: Option<String>,
        #[serde(default)]
        worktree_base: Option<String>,
    },
    /// Install, update or remove the engine `engine` (a catalog id with a nixpkgs attribute) in
    /// the agent's Nix profile. The reply is preceded by `{"progress":"<line>"}` lines.
    Engine {
        engine: String,
        action: EngineAction,
    },
    /// Build `<project>/.dune/packages.nix` (the one of `session`'s worktree when set) with Nix
    /// in the project's sandbox and link the result for the agents' `PATH`.
    BuildEnv {
        project: String,
        #[serde(default)]
        session: Option<String>,
    },
    /// Remove the project's env link (its package set is gone). Answers `done`.
    RemoveEnv {
        project: String,
    },
}

/// What an `engine` request does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineAction {
    Install,
    Update,
    Remove,
}

/// Start a holder for `session` that runs `engine_argv` in the sandbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnHolder {
    pub session: String,
    pub engine_argv: Vec<String>,
    /// Which engine account variable the launcher sets (required; unknown values are refused).
    pub engine_kind: EngineKind,
    /// The project name under the projects root; `None` works in a per-session scratch dir.
    #[serde(default)]
    pub project: Option<String>,
    /// The engine account name; the launcher sets the engine variable to its directory.
    #[serde(default)]
    pub account: Option<String>,
    /// Only `DUNE_HOLD_IDLE_TTL` and `DUNE_HOLD_JOURNAL_CAP`.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Work in the session's worktree of `project` instead of its folder.
    #[serde(default)]
    pub worktree: bool,
}

/// The kind of engine, which names its account variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineKind {
    Claude,
    Codex,
    /// Any other ACP command: no account variable.
    Acp,
}

impl EngineKind {
    /// The variable set to the account dir: `CLAUDE_CONFIG_DIR`, `CODEX_HOME` or none.
    pub fn account_var(self) -> Option<&'static str> {
        match self {
            Self::Claude => Some("CLAUDE_CONFIG_DIR"),
            Self::Codex => Some("CODEX_HOME"),
            Self::Acp => None,
        }
    }
}

impl Request {
    /// The request as one line (without the newline), with `"v":1`.
    pub fn to_line(&self) -> String {
        let mut value = serde_json::to_value(self).unwrap_or(Value::Null);

        if let Value::Object(map) = &mut value {
            map.insert("v".to_owned(), Value::from(LAUNCHER_PROTOCOL));
        }

        value.to_string()
    }
}

/// Decodes a request line, or the error reply to send back.
pub fn decode_request(line: &str) -> Result<Request, Reply> {
    let value: Value = serde_json::from_str(line)
        .map_err(|error| Reply::bad_request(format!("not a JSON request: {error}")))?;

    check_version(&value)?;

    Request::deserialize(&value).map_err(|error| Reply::bad_request(error.to_string()))
}

fn check_version(value: &Value) -> Result<(), Reply> {
    match value.get("v").and_then(Value::as_u64) {
        Some(LAUNCHER_PROTOCOL) => Ok(()),
        Some(v) if v > LAUNCHER_PROTOCOL => Err(Reply::bad_request(format!(
            "launcher protocol {LAUNCHER_PROTOCOL} cannot serve v{v}"
        ))),
        _ => Err(Reply::bad_request(
            "a request needs \"v\":1 (the launcher protocol version)",
        )),
    }
}
