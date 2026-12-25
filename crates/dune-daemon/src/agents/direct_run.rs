//! What the direct spawner runs outside the daemon's own process: project commands and the
//! holder, each in its own process group.

use std::ffi::{OsStr, OsString};
use std::fs::OpenOptions;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use super::{HolderHandle, SpawnError};

pub const SOCKET: &str = "hold.sock";
const LOG: &str = "hold.log";
const READY_LIMIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(50);
const TAIL_LINES: usize = 20;

/// How much of a failed command's output is shown.
const TAIL_BYTES: usize = 2048;

/// The variables the daemon's own environment lends to what it spawns: no secret among them.
const LENT: [&str; 5] = ["PATH", "HOME", "USER", "LANG", "TERM"];

/// The allowlisted environment for a child, copied from the daemon's.
pub fn lent_env() -> Vec<(OsString, OsString)> {
    LENT.iter()
        .filter_map(|name| std::env::var_os(name).map(|value| ((*name).into(), value)))
        .collect()
}

/// `argv` under umask 022 (so the folder it makes is readable), without a git password prompt,
/// killing its whole process group after `limit`. A failure carries the tail of the output.
pub async fn run(argv: &[&OsStr], limit: Duration) -> Result<(), RunFailure> {
    let mut command = tokio::process::Command::new("sh");

    command
        .args(["-c", "umask 022 && exec \"$@\"", "sh"])
        .args(argv)
        .env_clear()
        .envs(lent_env())
        .env("GIT_TERMINAL_PROMPT", "0")
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);

    let child = command
        .spawn()
        .map_err(|error| RunFailure::Other(format!("cannot run sh: {error}")))?;

    let pid = child.id();

    match tokio::time::timeout(limit, child.wait_with_output()).await {
        Ok(Ok(output)) if output.status.success() => Ok(()),
        Ok(Ok(output)) => Err(RunFailure::Other(format!(
            "{}: {}",
            output.status,
            tail(&output.stderr)
        ))),
        Ok(Err(error)) => Err(RunFailure::Other(error.to_string())),
        Err(_) => {
            if let Some(pid) = pid {
                let _ = dune_acp::process::kill_group(pid);
            }

            Err(RunFailure::TimedOut(limit))
        }
    }
}

/// Why a project command failed.
pub enum RunFailure {
    Other(String),
    TimedOut(Duration),
}

impl RunFailure {
    pub fn into_error(self, what: &str) -> SpawnError {
        match self {
            Self::Other(message) => SpawnError::Internal(format!("{what} failed: {message}")),
            Self::TimedOut(limit) => SpawnError::Internal(format!(
                "{what} failed: timed out after {} s",
                limit.as_secs()
            )),
        }
    }
}

fn tail(bytes: &[u8]) -> String {
    let start = bytes.len().saturating_sub(TAIL_BYTES);

    String::from_utf8_lossy(bytes.get(start..).unwrap_or_default())
        .trim()
        .to_owned()
}

/// The last `lines` lines of a file, empty when it cannot be read.
pub fn log_tail(path: &Path, lines: usize) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let all: Vec<&str> = text.lines().collect();

    all.get(all.len().saturating_sub(lines)..)
        .unwrap_or_default()
        .join("\n")
}

/// Forks the holder in its own process group and waits until its socket accepts.
pub async fn start_holder(
    argv: &[OsString],
    env: Vec<(OsString, OsString)>,
    session_dir: &Path,
) -> Result<HolderHandle, SpawnError> {
    let internal =
        |what: &str, error: std::io::Error| SpawnError::Internal(format!("{what}: {error}"));
    let log_path = session_dir.join(LOG);
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|error| internal("cannot open the holder log", error))?;

    let (program, args) = argv
        .split_first()
        .ok_or_else(|| SpawnError::Internal("empty holder command".into()))?;
    let mut child = tokio::process::Command::new(program)
        .args(args)
        .env_clear()
        .envs(env)
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(
            log.try_clone()
                .map_err(|error| internal("cannot share the log", error))?,
        )
        .stderr(log)
        .process_group(0)
        .spawn()
        .map_err(|error| internal("cannot start the holder", error))?;

    let socket = session_dir.join(SOCKET);
    let deadline = Instant::now() + READY_LIMIT;

    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(SpawnError::Internal(format!(
                "the holder exited ({status}) before listening: {}",
                log_tail(&log_path, TAIL_LINES)
            )));
        }

        if UnixStream::connect(&socket).is_ok() {
            // Reap the holder when it ends; it outlives this call.
            tokio::spawn(async move {
                let _ = child.wait().await;
            });

            return Ok(HolderHandle { socket });
        }

        if Instant::now() >= deadline {
            if let Some(pid) = child.id() {
                let _ = dune_acp::process::kill_group(pid);
            }

            return Err(SpawnError::Internal(format!(
                "the holder did not listen within {} s: {}",
                READY_LIMIT.as_secs(),
                log_tail(&log_path, TAIL_LINES)
            )));
        }

        tokio::time::sleep(POLL).await;
    }
}
