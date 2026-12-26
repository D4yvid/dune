//! Running one nix command as the agent user, with its stderr streamed as progress.

use std::ffi::OsString;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

use super::lines::{ProgressSink, pump, tail_bytes};
use crate::Context;
use crate::projects::{CA_VARS, agent_env, visible_ca};
use crate::sandboxed::{Failure, exit_code, kill_group};

/// The part of nix's own text (its end) that goes into a failure message.
const NIX_TEXT_BYTES: usize = 1200;

/// The environment of a nix command: the agent's project environment, unfree packages allowed
/// (`--impure` lets that reach the flake), and the CA bundle variables of the launcher (`inherited`)
/// that name a file the agent can read.
pub fn engine_env(
    ctx: &Context,
    inherited: impl Fn(&str) -> Option<OsString>,
) -> Vec<(OsString, OsString)> {
    let mut env = agent_env(ctx);

    env.push(("NIXPKGS_ALLOW_UNFREE".into(), "1".into()));

    for var in CA_VARS {
        if let Some(value) = inherited(var).filter(|value| visible_ca(value.as_ref())) {
            env.push((var.into(), value));
        }
    }

    env
}

/// Runs one command with stderr streamed as progress, for up to `limit`.
pub(super) async fn run_step(
    ctx: &Context,
    argv: &[OsString],
    sink: &mut ProgressSink,
    limit: Duration,
) -> Result<(), Failure> {
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| Failure::bad_request("empty command"))?;
    let mut command = Command::new(program);

    command
        .args(args)
        .env_clear()
        .envs(engine_env(ctx, |var| std::env::var_os(var)))
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);

    let mut child = command
        .spawn()
        .map_err(|error| Failure::failed(format!("cannot run nix: {error}")))?;
    let stderr = child.stderr.take();
    let pid = child.id();
    let finished = tokio::time::timeout(limit, async {
        tokio::join!(child.wait(), pump(stderr, sink))
    })
    .await;

    let Ok((status, tail)) = finished else {
        kill_group(pid);

        let _ = child.wait().await;

        return Err(Failure::timed_out(format!("still running after {limit:?}")));
    };

    let code = status
        .map(exit_code)
        .map_err(|error| Failure::failed(error.to_string()))?;

    if code != 0 {
        return Err(Failure::failed(format!(
            "exit status {code}: {}",
            tail_bytes(&tail.join(" | "), NIX_TEXT_BYTES)
        )));
    }

    Ok(())
}
