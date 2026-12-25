//! What the direct spawner runs outside the daemon's own process: project commands and the
//! holder, each in its own process group.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub use dune_launcher::projects::read_capped;

use super::SpawnError;

pub const SOCKET: &str = "hold.sock";
const LOG: &str = "hold.log";
const READY_LIMIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(50);
const TAIL_LINES: usize = 20;
/// How long stderr gets to reach EOF once the command's group has been killed.
const DRAIN_GRACE: Duration = Duration::from_secs(1);
/// How much of a command's stderr is kept in memory.
const CAPTURE_BYTES: usize = 64 << 10;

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
/// killing its whole process group after `limit`. Its stdout is discarded; a failure carries the
/// tail of its stderr, of which at most [`CAPTURE_BYTES`] are ever kept.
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
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);

    let mut child = command
        .spawn()
        .map_err(|error| RunFailure::Other(format!("cannot run sh: {error}")))?;

    let pid = child.id();
    let stderr = tokio::spawn(read_capped(child.stderr.take(), CAPTURE_BYTES));
    let waited = tokio::time::timeout(limit, child.wait()).await;

    // Whatever ended the command, its group goes too: a background helper (an ssh control
    // master, say) must not outlive it or keep stderr open. The leader is already reaped here
    // (tokio's `wait`), so the pgid could in theory belong to someone else; that needs the pid to
    // be recycled within microseconds while no group member keeps it reserved, and a live
    // helper is exactly what keeps it reserved. The launcher's kill-before-reap
    // (`wait_exited_without_reaping`) is blocking and cannot share tokio's child, so this stays.
    if let Some(pid) = pid {
        let _ = dune_acp::process::kill_group(pid);
    }

    let kept = match tokio::time::timeout(DRAIN_GRACE, stderr).await {
        Ok(kept) => kept.unwrap_or_default(),
        Err(_) => Vec::new(),
    };

    match waited {
        Ok(Ok(status)) if status.success() => Ok(()),
        Ok(Ok(status)) => Err(RunFailure::Other(format!("{status}: {}", tail(&kept)))),
        Ok(Err(error)) => Err(RunFailure::Other(error.to_string())),
        Err(_) => Err(RunFailure::TimedOut(limit)),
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
async fn log_tail(path: &Path, lines: usize) -> String {
    let text = tokio::fs::read_to_string(path).await.unwrap_or_default();
    let all: Vec<&str> = text.lines().collect();

    all.get(all.len().saturating_sub(lines)..)
        .unwrap_or_default()
        .join("\n")
}

/// Kills a holder's process group when dropped while armed.
struct GroupGuard(Option<u32>);

impl GroupGuard {
    fn disarm(&mut self) {
        self.0 = None;
    }
}

impl Drop for GroupGuard {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            let _ = dune_acp::process::kill_group(pid);
        }
    }
}

/// The holders this process started and has not reaped yet, by session: their pid is also their
/// process group.
#[derive(Clone, Debug, Default)]
pub struct HolderPids(Arc<Mutex<HashMap<String, u32>>>);

impl HolderPids {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, u32>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn get(&self, session: &str) -> Option<u32> {
        self.lock().get(session).copied()
    }

    /// Forgets `session` if `pid` is still its holder.
    fn remove(&self, session: &str, pid: u32) {
        let mut pids = self.lock();

        if pids.get(session) == Some(&pid) {
            pids.remove(session);
        }
    }
}

/// Forks the holder of `session` in its own process group and waits until its socket accepts.
/// The holder is listed in `pids` until it is reaped.
pub async fn start_holder(
    argv: &[OsString],
    env: Vec<(OsString, OsString)>,
    session_dir: &Path,
    (session, pids): (&str, &HolderPids),
) -> Result<PathBuf, SpawnError> {
    let internal =
        |what: &str, error: std::io::Error| SpawnError::Internal(format!("{what}: {error}"));
    let log_path = session_dir.join(LOG);
    let log = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .await
        .map_err(|error| internal("cannot open the holder log", error))?
        .into_std()
        .await;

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

    // Until the holder is handed to its reaper, a dropped request must not leave it running.
    let mut guard = GroupGuard(child.id());
    let socket = session_dir.join(SOCKET);
    let deadline = Instant::now() + READY_LIMIT;

    loop {
        if let Ok(Some(status)) = child.try_wait() {
            guard.disarm();

            return Err(SpawnError::Internal(format!(
                "the holder exited ({status}) before listening: {}",
                log_tail(&log_path, TAIL_LINES).await
            )));
        }

        if tokio::net::UnixStream::connect(&socket).await.is_ok() {
            guard.disarm();

            let (session, pids) = (session.to_owned(), pids.clone());

            if let Some(pid) = child.id() {
                pids.lock().insert(session.clone(), pid);
            }

            // Reap the holder when it ends; it outlives this call.
            tokio::spawn(async move {
                let pid = child.id();
                let _ = child.wait().await;

                if let Some(pid) = pid {
                    pids.remove(&session, pid);
                }
            });

            return Ok(socket);
        }

        if Instant::now() >= deadline {
            return Err(SpawnError::Internal(format!(
                "the holder did not listen within {} s: {}",
                READY_LIMIT.as_secs(),
                log_tail(&log_path, TAIL_LINES).await
            )));
        }

        tokio::time::sleep(POLL).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_capped_reader_keeps_only_the_last_bytes() {
        let data: Vec<u8> = (0..200_000u32)
            .map(|n| u8::try_from(n % 251).unwrap())
            .collect();
        let kept = read_capped(Some(&data[..]), 1000).await;

        assert_eq!(kept.len(), 1000);
        assert_eq!(kept, data[data.len() - 1000..]);
    }

    #[tokio::test]
    async fn a_grandchild_holding_stderr_does_not_hang_the_command() {
        let argv = [
            OsStr::new("sh"),
            "-c".as_ref(),
            "sleep 30 & exit 1".as_ref(),
        ];
        let ran = tokio::time::timeout(Duration::from_secs(5), run(&argv, Duration::from_secs(20)))
            .await
            .unwrap();

        assert!(matches!(ran, Err(RunFailure::Other(_))));
    }
}
