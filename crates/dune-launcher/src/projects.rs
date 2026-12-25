//! Project folders: created and cloned as the agent user (root never writes in the projects
//! root), and imported after the path policy.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt};

use crate::Context;
use crate::policy::{check_clone_url, check_import_path, check_name};
use crate::protocol::{ErrorCode, Reply};

const CREATE_TIMEOUT: Duration = Duration::from_secs(60);
const CLONE_TIMEOUT: Duration = Duration::from_secs(600);
/// How much of a failed command's stderr is kept, and how many of its lines are shown.
const STDERR_BYTES: usize = 64 << 10;
const STDERR_LINES: usize = 20;

/// The `PATH` of project commands (and of git's ssh): the system-wide profile only, never the
/// agent's own Nix profile, since these commands run outside the sandbox.
pub const PROJECT_PATH: &str = "/nix/var/nix/profiles/default/bin";

/// `setpriv` as the agent user, then `argv` under umask 022 (like the holder), so `dune` can
/// read the project. The launcher's own umask is 077 and an exec cannot change it without
/// `pre_exec`, hence the `sh` step; `sh` is the absolute path resolved at start.
pub fn agent_command(ctx: &Context, argv: &[OsString]) -> Vec<OsString> {
    let agent = ctx.agent.name.as_str();
    let mut command: Vec<OsString> = vec![
        ctx.setpriv.clone().into(),
        "--reuid".into(),
        agent.into(),
        "--regid".into(),
        agent.into(),
        "--clear-groups".into(),
        ctx.sh.clone().into(),
        "-c".into(),
        "umask 022 && exec \"$@\"".into(),
        "sh".into(),
    ];

    command.extend(argv.iter().cloned());

    command
}

/// The environment of the agent's project commands: no inherited variable, no password prompt.
pub fn agent_env(ctx: &Context) -> Vec<(OsString, OsString)> {
    vec![
        ("PATH".into(), PROJECT_PATH.into()),
        ("HOME".into(), ctx.agent_home.clone().into()),
        ("USER".into(), ctx.agent.name.clone().into()),
        ("GIT_TERMINAL_PROMPT".into(), "0".into()),
    ]
}

/// `mkdir` then `git init`, as the agent user.
pub async fn create(ctx: &Context, name: &str) -> Reply {
    let target = match new_target(ctx, name) {
        Ok(target) => target,
        Err(reply) => return reply,
    };

    let mkdir = [OsString::from("mkdir"), "--".into(), target.clone().into()];

    if let Err(failure) = run_as_agent(ctx, &mkdir, CREATE_TIMEOUT).await {
        return exists_or_failed(&target, failure.message);
    }

    let init = [
        ctx.git.clone().into(),
        "init".into(),
        "--quiet".into(),
        "--".into(),
        target.clone().into(),
    ];

    match run_as_agent(ctx, &init, CREATE_TIMEOUT).await {
        Ok(()) => Reply::Project { path: target },
        Err(failure) => Reply::failed(format!("git init failed: {}", failure.message)),
    }
}

/// `git clone -- <url> <root>/<name>` as the agent user, for up to ten minutes.
pub async fn clone(ctx: &Context, name: &str, url: &str) -> Reply {
    if let Err(error) = check_clone_url(url) {
        return Reply::bad_request(error.0);
    }

    let target = match new_target(ctx, name) {
        Ok(target) => target,
        Err(reply) => return reply,
    };

    let argv = [
        ctx.git.clone().into(),
        "clone".into(),
        "--quiet".into(),
        "--".into(),
        url.into(),
        target.clone().into(),
    ];

    match run_as_agent(ctx, &argv, CLONE_TIMEOUT).await {
        Ok(()) => Reply::Project { path: target },
        Err(failure) if failure.timed_out => {
            // A killed clone leaves a partial folder behind; the name was free before it.
            let remove = [
                OsString::from("rm"),
                "-rf".into(),
                "--".into(),
                target.into(),
            ];

            let _ = run_as_agent(ctx, &remove, CREATE_TIMEOUT).await;

            Reply::failed(format!("git clone failed: {}", failure.message))
        }
        Err(failure) => exists_or_failed(&target, format!("git clone failed: {}", failure.message)),
    }
}

/// An existing folder directly inside the projects root.
pub fn import(ctx: &Context, path: &Path) -> Reply {
    match check_import_path(path, &ctx.projects_root) {
        Ok(path) => Reply::Project { path },
        Err(error) => Reply::bad_request(error.0),
    }
}

/// `<root>/<name>` for a valid name that is not taken (not even by a dangling symlink).
fn new_target(ctx: &Context, name: &str) -> Result<PathBuf, Reply> {
    check_name("project", name).map_err(|error| Reply::bad_request(error.0))?;

    let target = ctx.projects_root.join(name);

    if target.symlink_metadata().is_ok() {
        return Err(conflict(&target));
    }

    Ok(target)
}

fn conflict(target: &Path) -> Reply {
    Reply::error(
        ErrorCode::Conflict,
        format!("{} already exists", target.display()),
    )
}

/// A failure that left the folder in place was a race with another create: a conflict.
fn exists_or_failed(target: &Path, message: String) -> Reply {
    if target.symlink_metadata().is_ok() {
        return conflict(target);
    }

    Reply::failed(message)
}

/// Why an agent command failed: the tail of its stderr, or the time limit.
struct Failure {
    message: String,
    timed_out: bool,
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            message,
            timed_out: false,
        }
    }
}

/// Runs `argv` as the agent user in its own process group, killing the group after `limit`.
async fn run_as_agent(ctx: &Context, argv: &[OsString], limit: Duration) -> Result<(), Failure> {
    let command = agent_command(ctx, argv);
    let (program, args) = command
        .split_first()
        .ok_or_else(|| Failure::from("empty command".to_owned()))?;

    let mut child = tokio::process::Command::new(program)
        .args(args)
        .env_clear()
        .envs(agent_env(ctx))
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| format!("cannot run {}: {error}", program.to_string_lossy()))?;

    let stderr = tokio::spawn(read_tail(child.stderr.take()));
    let pid = child.id();

    let status = match tokio::time::timeout(limit, child.wait()).await {
        Ok(status) => status.map_err(|error| error.to_string())?,
        Err(_) => {
            kill_group(pid);

            let _ = child.wait().await;

            return Err(Failure {
                message: format!("timed out after {} s", limit.as_secs()),
                timed_out: true,
            });
        }
    };

    let tail = stderr.await.unwrap_or_default();

    if !status.success() {
        return Err(Failure::from(format!("{status}: {tail}")));
    }

    Ok(())
}

fn kill_group(pid: Option<u32>) {
    if let Some(pid) = pid
        && let Err(error) = dune_acp::process::kill_group(pid)
    {
        tracing::warn!(pid, %error, "cannot kill a timed-out command");
    }
}

/// The last lines of a stream, keeping at most [`STDERR_BYTES`] of it in memory.
async fn read_tail(stream: Option<impl AsyncRead + Unpin>) -> String {
    let kept = read_capped(stream, STDERR_BYTES).await;

    crate::fsdirs::last_lines(&String::from_utf8_lossy(&kept), STDERR_LINES)
}

/// The last `cap` bytes of a stream, never holding more than `cap` of it in memory.
pub async fn read_capped(stream: Option<impl AsyncRead + Unpin>, cap: usize) -> Vec<u8> {
    let Some(mut stream) = stream else {
        return Vec::new();
    };

    let mut kept: Vec<u8> = Vec::new();
    let mut buffer = [0u8; 8192];

    while let Ok(read) = stream.read(&mut buffer).await {
        let Some(chunk) = buffer.get(..read).filter(|chunk| !chunk.is_empty()) else {
            break;
        };

        kept.extend_from_slice(chunk);

        if kept.len() > cap {
            kept.drain(..kept.len() - cap);
        }
    }

    kept
}
