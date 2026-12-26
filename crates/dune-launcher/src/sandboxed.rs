//! Commands the launcher runs as the agent user inside a project's bubblewrap sandbox: `git
//! clone` now, and every other git command dune runs on a project repo. The agent controls the
//! repo, so git runs with its hooks and fsmonitor off ([`GIT_BASE_ARGS`]) and never as root or
//! outside the sandbox. The sandbox keeps the network (core spec §7).

use std::ffi::OsString;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use crate::Context;
use crate::projects::{agent_command, agent_env};
use crate::protocol::Reply;
use crate::sandbox::{SandboxSpec, WorkDir, sandbox_argv};
use crate::tail::{read_capped, read_head};

pub use crate::gitargs::{AUDITED_GIT_VERSION, GIT_BASE_ARGS, unaudited_git_warning};

/// How much of a command's stdout is kept (its start), and of its stderr (its end).
pub const STDOUT_BYTES: usize = 1 << 20;
const STDERR_BYTES: usize = 64 << 10;
/// The end of stderr an [`Output`] carries.
const STDERR_TAIL_BYTES: usize = 4 << 10;

/// Why a command gave no [`Output`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    BadRequest,
    Failed,
    TimedOut,
}

/// A command that could not start, hit its time limit, or was refused before it ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub kind: FailureKind,
    pub message: String,
}

impl Failure {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(FailureKind::BadRequest, message)
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self::new(FailureKind::Failed, message)
    }

    pub fn timed_out(message: impl Into<String>) -> Self {
        Self::new(FailureKind::TimedOut, message)
    }

    fn new(kind: FailureKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The launcher reply for a failure of `what` (such as `git clone`).
    pub fn reply(&self, what: &str) -> Reply {
        match self.kind {
            FailureKind::BadRequest => Reply::bad_request(self.message.clone()),
            FailureKind::Failed => Reply::failed(format!("{what} failed: {}", self.message)),
            FailureKind::TimedOut => Reply::failed(format!("{what} timed out: {}", self.message)),
        }
    }
}

/// A command that ran and exited, with any status: git answers some questions with exit 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    /// Its first MiB, as text.
    pub stdout: String,
    /// The last 4 KiB of its stderr, as text.
    pub stderr_tail: String,
    /// The exit code, or 128 plus the signal that ended it.
    pub status: i32,
}

impl Output {
    pub fn new(stdout: String, stderr_tail: String, status: i32) -> Self {
        Self {
            stdout,
            stderr_tail,
            status,
        }
    }

    /// The output of a successful command; a non-zero status is a failure with the stderr tail.
    pub fn check(self) -> Result<Self, Failure> {
        if self.status != 0 {
            return Err(Failure::failed(format!(
                "exit status {}: {}",
                self.status,
                self.stderr_tail.trim()
            )));
        }

        Ok(self)
    }
}

/// The sandbox of a launcher git command on the repo at `source`, shown at `/work/<name>`: no
/// engine account. `name` must have passed the name policy.
pub fn repo_spec(
    ctx: &Context,
    source: PathBuf,
    name: &str,
    worktrees: Option<PathBuf>,
) -> SandboxSpec {
    SandboxSpec {
        agent_user: ctx.agent.name.clone(),
        agent_home: ctx.agent_home.clone(),
        dune_bin: ctx.dune_bin.clone(),
        work: WorkDir::Repo {
            source,
            name: name.to_owned(),
            worktrees,
        },
        account: None,
        setenv: Vec::new(),
        mcp_dir: None,
        env: None,
    }
}

/// `argv` inside the sandbox of `spec`, as the agent user: `setpriv … bwrap … -- argv…`.
pub fn sandboxed_command(ctx: &Context, spec: &SandboxSpec, argv: &[OsString]) -> Vec<OsString> {
    let mut inner: Vec<OsString> = vec![ctx.bwrap.clone().into()];

    inner.extend(sandbox_argv(spec));
    inner.push("--".into());
    inner.extend(argv.iter().cloned());

    agent_command(ctx, &inner)
}

/// Runs `argv` inside the sandbox of `spec`, as the agent user, for up to `limit`.
pub async fn run_sandboxed(
    ctx: &Context,
    spec: &SandboxSpec,
    argv: &[OsString],
    limit: Duration,
) -> Result<Output, Failure> {
    run_command(ctx, &sandboxed_command(ctx, spec, argv), limit).await
}

/// Runs `command` (program first) from `/` with the agent's environment, in its own process
/// group, and kills that group when it outlives `limit`.
pub(crate) async fn run_command(
    ctx: &Context,
    command: &[OsString],
    limit: Duration,
) -> Result<Output, Failure> {
    let (program, args) = command
        .split_first()
        .ok_or_else(|| Failure::bad_request("empty command"))?;
    let mut command = tokio::process::Command::new(program);

    command
        .args(args)
        .env_clear()
        .envs(agent_env(ctx))
        .current_dir("/");

    run_child(command, limit).await
}

/// Runs a prepared `command` with no stdin and piped output, in its own process group, and
/// kills that group when it outlives `limit`. Stdout keeps its first MiB, stderr its last 4 KiB.
pub async fn run_child(
    mut command: tokio::process::Command,
    limit: Duration,
) -> Result<Output, Failure> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| {
            let program = command
                .as_std()
                .get_program()
                .to_string_lossy()
                .into_owned();

            Failure::failed(format!("cannot run {program}: {error}"))
        })?;

    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let pid = child.id();
    let finished = tokio::time::timeout(limit, async {
        tokio::join!(
            child.wait(),
            read_head(stdout, STDOUT_BYTES),
            read_capped(stderr, STDERR_BYTES),
        )
    })
    .await;

    let Ok((status, stdout, stderr)) = finished else {
        kill_group(pid);

        let _ = child.wait().await;

        return Err(Failure::timed_out(format!("still running after {limit:?}")));
    };

    let status = status.map_err(|error| Failure::failed(error.to_string()))?;
    let tail = stderr.get(stderr.len().saturating_sub(STDERR_TAIL_BYTES)..);

    Ok(Output::new(
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(tail.unwrap_or_default()).into_owned(),
        exit_code(status),
    ))
}

pub(crate) fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .or_else(|| status.signal().map(|signal| signal.saturating_add(128)))
        .unwrap_or(-1)
}

pub(crate) fn kill_group(pid: Option<u32>) {
    if let Some(pid) = pid
        && let Err(error) = dune_acp::process::kill_group(pid)
    {
        tracing::warn!(pid, %error, "cannot kill a timed-out command");
    }
}
