//! One engine operation: `nix profile add|remove|rollback` as the agent user, with the lines
//! nix prints sent on as progress.

use std::ffi::OsString;
use std::time::Duration;

use tokio::sync::mpsc;

pub use super::command::engine_env;
use super::command::run_step;
use super::lines::{ProgressSink, cap_bytes, tail_bytes};
use super::manifest::Installed;
use super::profile::{generation, read_manifest};
use super::{EngineSpec, Progress, check_engine, profile_in};
use crate::Context;
use crate::fsdirs::{Owner, ensure_dir};
use crate::projects::agent_command;
use crate::protocol::{EngineAction, ErrorCode, Reply};
use crate::sandboxed::Failure;

/// The longest one nix command runs.
pub const ENGINE_LIMIT: Duration = Duration::from_secs(30 * 60);
/// What a reply message may hold, so the reply line stays under the client's 4 KiB line cap.
const MESSAGE_BYTES: usize = 2048;
/// The parts of a message: the reason, and the rollback's reason.
const REASON_BYTES: usize = 1200;
const ROLLBACK_BYTES: usize = 500;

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

/// `nix profile rollback --to <generation>`: back to a generation that had the engine.
pub fn rollback_step(ctx: &Context, generation: u64) -> Vec<OsString> {
    nix(
        ctx,
        &[
            "rollback".into(),
            "--profile".into(),
            profile(ctx),
            "--to".into(),
            generation.to_string().into(),
        ],
    )
}

/// Runs `action` on `engine`, sending nix's lines on `progress`. Only one runs at a time. An
/// update of an engine the profile does not list is an install.
pub async fn engine_op(
    ctx: &Context,
    engine: &str,
    action: EngineAction,
    progress: mpsc::Sender<Progress>,
) -> Reply {
    engine_op_limited(ctx, engine, action, &progress, ENGINE_LIMIT).await
}

/// [`engine_op`] with `limit` for each nix command. The one place that caps a failure message.
pub async fn engine_op_limited(
    ctx: &Context,
    engine: &str,
    action: EngineAction,
    progress: &mpsc::Sender<Progress>,
    limit: Duration,
) -> Reply {
    match guarded(ctx, engine, action, progress, limit).await {
        Reply::Error { error, message } => Reply::error(error, cap_bytes(&message, MESSAGE_BYTES)),
        reply => reply,
    }
}

async fn guarded(
    ctx: &Context,
    engine: &str,
    action: EngineAction,
    progress: &mpsc::Sender<Progress>,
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

    let action = match action {
        EngineAction::Update if !listed(ctx, spec).await => EngineAction::Install,
        other => other,
    };

    run_steps(
        ctx,
        spec,
        action,
        &mut ProgressSink::new(progress.clone()),
        limit,
    )
    .await
}

/// Whether the agent's profile lists the engine.
async fn listed(ctx: &Context, spec: &EngineSpec) -> bool {
    let profile = profile_in(&ctx.profiles_root, &ctx.agent.name);
    let manifest = tokio::task::spawn_blocking(move || read_manifest(&profile))
        .await
        .unwrap_or_default();

    manifest
        .iter()
        .any(|item: &Installed| item.element == spec.element)
}

async fn run_steps(
    ctx: &Context,
    spec: &EngineSpec,
    action: EngineAction,
    sink: &mut ProgressSink,
    limit: Duration,
) -> Reply {
    let profile = profile_in(&ctx.profiles_root, &ctx.agent.name);
    let mut before = None;

    for (index, step) in steps(ctx, spec, action).iter().enumerate() {
        if action == EngineAction::Update && index == 0 {
            before = generation(&profile);
        }

        let Err(failure) = run_step(ctx, step, sink, limit).await else {
            continue;
        };

        if action == EngineAction::Update && index > 0 {
            return after_failed_add(ctx, sink, limit, &failure, before).await;
        }

        return failure.reply(&format!("nix profile {}", verb(action, index)));
    }

    Reply::Done
}

/// The nix verb of step `index` of `action`.
fn verb(action: EngineAction, index: usize) -> &'static str {
    match (action, index) {
        (EngineAction::Install, _) | (EngineAction::Update, 1..) => "add",
        (EngineAction::Update, 0) | (EngineAction::Remove, _) => "remove",
    }
}

/// The add of an update failed after the remove worked. When the remove made a generation (the
/// link moved from `before`), roll back to `before` once, and say what is left. When it made none
/// there is nothing to roll back to.
async fn after_failed_add(
    ctx: &Context,
    sink: &mut ProgressSink,
    limit: Duration,
    failed: &Failure,
    before: Option<u64>,
) -> Reply {
    let reason = tail_bytes(&failed.message, REASON_BYTES);
    let profile = profile_in(&ctx.profiles_root, &ctx.agent.name);

    let Some(before) = before else {
        return Reply::failed(format!(
            "update failed; the engine may be missing: {reason}"
        ));
    };

    if generation(&profile) == Some(before) {
        return Reply::failed(format!("nix profile add failed: {reason}"));
    }

    match run_step(ctx, &rollback_step(ctx, before), sink, limit).await {
        Ok(()) => Reply::failed(format!(
            "update failed; the previous version is back: {reason}"
        )),
        Err(rollback) => Reply::failed(format!(
            "update failed and the rollback failed too ({}): {reason}",
            tail_bytes(&rollback.message, ROLLBACK_BYTES)
        )),
    }
}

/// `<profiles>/per-user/<agent>`, owned by the agent. The profiles folder must exist (it is
/// opened without following a link); `per-user`, if missing, is made 0755 as the launcher's own
/// user (root in production).
async fn make_profile_dir(ctx: &Context) -> std::io::Result<()> {
    let root = ctx.profiles_root.clone();
    let agent = ctx.agent.clone();

    tokio::task::spawn_blocking(move || {
        let me = Owner {
            uid: rustix::process::geteuid().as_raw(),
            gid: rustix::process::getegid().as_raw(),
            mode: 0o755,
        };
        let leaf = Owner {
            uid: agent.uid,
            gid: agent.gid,
            mode: 0o755,
        };

        ensure_dir(&root, &["per-user", agent.name.as_str()], me, leaf).map(drop)
    })
    .await
    .map_err(std::io::Error::other)?
}
