//! The holder command: `setpriv` drops to the agent user, `bwrap` builds the sandbox, and
//! `dune hold` runs inside it as the sandbox's command, so the holder and every agent process die
//! with the PID namespace. Built purely here; `holder.rs` runs it.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use crate::sandbox::{SandboxSpec, agent_path, sandbox_argv};

/// Environment variables passed through from the launcher when set: they carry no secrets.
const PASSED_THROUGH: [&str; 2] = ["LANG", "TERM"];

/// Everything [`holder_argv`] and [`holder_env`] need.
#[derive(Clone, Debug)]
pub struct HolderSpec {
    pub setpriv: PathBuf,
    pub bwrap: PathBuf,
    pub sandbox: SandboxSpec,
    pub session: String,
    /// The daemon's uid: the only peer the holder serves.
    pub client_uid: u32,
    /// The engine command, its program already resolved to an absolute path.
    pub engine_argv: Vec<OsString>,
}

/// The full command line, program first.
pub fn holder_argv(spec: &HolderSpec) -> Vec<OsString> {
    let agent = spec.sandbox.agent_user.as_str();
    let mut argv: Vec<OsString> = vec![
        spec.setpriv.clone().into(),
        "--reuid".into(),
        agent.into(),
        "--regid".into(),
        agent.into(),
        "--clear-groups".into(),
        spec.bwrap.clone().into(),
    ];

    argv.extend(sandbox_argv(&spec.sandbox));
    argv.extend([
        "--".into(),
        spec.sandbox.dune_bin.clone().into(),
        "hold".into(),
        "--session".into(),
        spec.session.clone().into(),
        "--dir".into(),
        spec.sandbox.session_dir.clone().into(),
        "--cwd".into(),
        spec.sandbox.work_dir().into(),
        "--client-uid".into(),
        spec.client_uid.to_string().into(),
        "--".into(),
    ]);
    argv.extend(spec.engine_argv.iter().cloned());

    argv
}

/// The holder's whole environment (the command starts from an empty one): `PATH`, `HOME`, `USER`,
/// `LANG` and `TERM` when the launcher has them, the engine variable, and the requested holder
/// limits, which the policy already restricted to `DUNE_HOLD_*`.
pub fn holder_env(
    spec: &HolderSpec,
    requested: &BTreeMap<String, String>,
    inherited: impl Fn(&str) -> Option<OsString>,
) -> Vec<(OsString, OsString)> {
    let sandbox = &spec.sandbox;
    let mut env: Vec<(OsString, OsString)> = vec![
        ("PATH".into(), agent_path(&sandbox.agent_user).into()),
        ("HOME".into(), sandbox.agent_home.clone().into()),
        ("USER".into(), sandbox.agent_user.clone().into()),
    ];

    for name in PASSED_THROUGH {
        if let Some(value) = inherited(name) {
            env.push((name.into(), value));
        }
    }

    if let Some(account) = &sandbox.account
        && let Some(var) = account.var
    {
        env.push((var.into(), account.dir.clone().into()));
    }

    env.extend(
        requested
            .iter()
            .map(|(key, value)| (key.into(), value.into())),
    );

    env
}

/// The engine account variable for an engine command: `CLAUDE_CONFIG_DIR` for Claude,
/// `CODEX_HOME` for Codex, recognised from `dune acp <engine>` or the program's file name.
pub fn engine_var(engine_argv: &[String]) -> Option<&'static str> {
    let name = match engine_argv {
        [dune, acp, engine, ..] if dune == "dune" && acp == "acp" => engine.as_str(),
        [program, ..] => Path::new(program)
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or_default(),
        [] => "",
    };

    if name.contains("claude") {
        Some("CLAUDE_CONFIG_DIR")
    } else if name.contains("codex") {
        Some("CODEX_HOME")
    } else {
        None
    }
}
