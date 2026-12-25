//! The holder command: `setpriv` drops to the agent user and runs `dune hold` outside the
//! sandbox; the holder starts `bwrap` (with `--die-with-parent` and its own PID namespace) as its
//! agent, so the agent never sees the holder or its socket, and dies with the holder. Built purely
//! here; `holder.rs` runs it.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::projects::PROJECT_PATH;
use crate::sandbox::{SandboxSpec, sandbox_argv};

/// Environment variables passed through from the launcher when set: they carry no secrets.
const PASSED_THROUGH: [&str; 2] = ["LANG", "TERM"];

/// Everything [`holder_argv`] and [`holder_env`] need.
#[derive(Clone, Debug)]
pub struct HolderSpec {
    pub setpriv: PathBuf,
    pub bwrap: PathBuf,
    pub sandbox: SandboxSpec,
    pub session: String,
    /// Holds `hold.sock` and `hold.log`; outside the sandbox.
    pub session_dir: PathBuf,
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
        spec.sandbox.dune_bin.clone().into(),
        "hold".into(),
        "--session".into(),
        spec.session.clone().into(),
        "--dir".into(),
        spec.session_dir.clone().into(),
        "--cwd".into(),
        spec.sandbox.work_source().into(),
        "--client-uid".into(),
        spec.client_uid.to_string().into(),
        "--".into(),
        spec.bwrap.clone().into(),
    ];

    argv.extend(sandbox_argv(&spec.sandbox));
    argv.push("--".into());
    argv.extend(spec.engine_argv.iter().cloned());

    argv
}

/// The holder's whole environment (the command starts from an empty one): `PATH` (the
/// system-wide profile only: the holder runs outside the sandbox, so it never resolves anything
/// through the agent-writable per-user profile; the sandbox sets the agent's own), `HOME`, `USER`,
/// `LANG` and `TERM` when the launcher has them, the engine variable, and the requested holder
/// limits, which the policy already restricted to `DUNE_HOLD_*`.
pub fn holder_env(
    spec: &HolderSpec,
    requested: &BTreeMap<String, String>,
    inherited: impl Fn(&str) -> Option<OsString>,
) -> Vec<(OsString, OsString)> {
    let sandbox = &spec.sandbox;
    let mut env: Vec<(OsString, OsString)> = vec![
        ("PATH".into(), PROJECT_PATH.into()),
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
