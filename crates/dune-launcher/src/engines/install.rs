//! One engine operation: `nix profile add|remove|rollback` as the agent user, with the lines
//! nix prints sent on as progress.

use std::ffi::OsString;
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;
use tokio::sync::mpsc;

use super::lines::pump;
use super::{EngineSpec, check_engine, profile_in};
use crate::Context;
use crate::fsdirs::{Owner, ensure_dir};
use crate::projects::{CA_VARS, agent_command, agent_env, visible_ca};
use crate::protocol::{EngineAction, ErrorCode, Reply};
use crate::sandboxed::{Failure, exit_code, kill_group};

/// The longest one nix command runs.
pub const ENGINE_LIMIT: Duration = Duration::from_secs(30 * 60);
/// How long a failure message gets, in characters.
const MESSAGE_CHARS: usize = 1000;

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

fn profile(ctx: &Context) -> OsString {
    profile_in(&ctx.profiles_root, &ctx.agent.name).into()
}

/// `nix profile <words…>` as the agent user.
fn nix(ctx: &Context, words: &[OsString]) -> Vec<OsString> {
    let mut argv = vec![ctx.nix.clone().into(), "profile".into()];

    argv.extend(words.iter().cloned());

    agent_command(ctx, &argv)
}

fn remove_step(ctx: &Context, spec: &EngineSpec) -> Vec<OsString> {
    nix(
        ctx,
        &[
            "remove".into(),
            "--profile".into(),
            profile(ctx),
            spec.element.into(),
        ],
    )
}

fn add_step(ctx: &Context, attr: &str) -> Vec<OsString> {
    nix(
        ctx,
        &[
            "add".into(),
            "--impure".into(),
            "--profile".into(),
            profile(ctx),
            format!("{}#{attr}", ctx.nixpkgs).into(),
        ],
    )
}

/// The nix commands of `action`, in order. An update moves the engine to dune's pin: nix's own
/// `upgrade` would stay on the locked revision, so it removes the element and adds it again.
pub fn steps(ctx: &Context, spec: &EngineSpec, action: EngineAction) -> Vec<Vec<OsString>> {
    let add = spec.attr.map(|attr| add_step(ctx, attr));
    let remove = remove_step(ctx, spec);

    match action {
        EngineAction::Install => add.into_iter().collect(),
        EngineAction::Update => std::iter::once(remove).chain(add).collect(),
        EngineAction::Remove => vec![remove],
    }
}

/// `nix profile rollback`: the generation before the last change.
pub fn rollback_step(ctx: &Context) -> Vec<OsString> {
    nix(ctx, &["rollback".into(), "--profile".into(), profile(ctx)])
}

/// Runs `action` on `engine`, sending nix's lines on `progress`. Only one runs at a time.
pub async fn engine_op(
    ctx: &Context,
    engine: &str,
    action: EngineAction,
    progress: mpsc::Sender<String>,
) -> Reply {
    engine_op_limited(ctx, engine, action, &progress, ENGINE_LIMIT).await
}

/// [`engine_op`] with `limit` for each nix command.
pub async fn engine_op_limited(
    ctx: &Context,
    engine: &str,
    action: EngineAction,
    progress: &mpsc::Sender<String>,
    limit: Duration,
) -> Reply {
    let spec = match check_engine(engine) {
        Ok(spec) => spec,
        Err(error) => return Reply::bad_request(error.0),
    };

    let Some(_slot) = ctx.engine_slot.try_claim() else {
        return Reply::error(ErrorCode::Conflict, "an engine install is running");
    };

    if let Err(error) = make_profile_dir(ctx).await {
        return Reply::failed(format!("cannot make the profile folder: {error}"));
    }

    for (index, step) in steps(ctx, spec, action).iter().enumerate() {
        let Err(failure) = run_step(ctx, step, progress, limit).await else {
            continue;
        };

        if action == EngineAction::Update && index > 0 {
            return rolled_back(ctx, progress, limit, &failure).await;
        }

        return failure.reply(&format!("nix profile {}", verb(action)));
    }

    Reply::Done
}

fn verb(action: EngineAction) -> &'static str {
    match action {
        EngineAction::Install => "add",
        EngineAction::Update => "update",
        EngineAction::Remove => "remove",
    }
}

/// The add of an update failed after the remove worked: roll back once, to the generation that
/// still had the engine, and say what is left.
async fn rolled_back(
    ctx: &Context,
    progress: &mpsc::Sender<String>,
    limit: Duration,
    failed: &Failure,
) -> Reply {
    let reason = cut(&failed.message);

    match run_step(ctx, &rollback_step(ctx), progress, limit).await {
        Ok(()) => Reply::failed(format!(
            "update failed; the previous version is back: {reason}"
        )),
        Err(rollback) => Reply::failed(format!(
            "update failed and the rollback failed too ({}): {reason}",
            cut(&rollback.message)
        )),
    }
}

fn cut(text: &str) -> String {
    text.chars().take(MESSAGE_CHARS).collect()
}

/// `<profiles>/per-user/<agent>`, owned by the agent. The folders on the way are made as the
/// launcher's own user (root in production).
async fn make_profile_dir(ctx: &Context) -> std::io::Result<()> {
    let root = ctx.profiles_root.clone();
    let agent = ctx.agent.clone();

    tokio::task::spawn_blocking(move || {
        let me = Owner {
            uid: rustix::process::geteuid().as_raw(),
            gid: rustix::process::getegid().as_raw(),
            mode: 0o1777,
        };
        let leaf = Owner {
            uid: agent.uid,
            gid: agent.gid,
            mode: 0o755,
        };

        std::fs::create_dir_all(&root)?;
        ensure_dir(&root, &["per-user", agent.name.as_str()], me, leaf).map(drop)
    })
    .await
    .map_err(std::io::Error::other)?
}

/// Runs one command with stderr streamed as progress, for up to `limit`.
async fn run_step(
    ctx: &Context,
    argv: &[OsString],
    progress: &mpsc::Sender<String>,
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
        tokio::join!(child.wait(), pump(stderr, progress))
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
            tail.join(" | ")
        )));
    }

    Ok(())
}
