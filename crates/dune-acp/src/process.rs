// Adapted from moe (crates/moe-acp/src/platform/{unix,linux}.rs), AGPL-3.0-only.
//! Agent processes: spawn one as the leader of its own process group, and signal that group.

use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};

use rustix::process::{Pid, Signal, WaitId, WaitIdOptions};

/// Starts `program` with piped stdio as the leader of a new process group, so the whole tree it
/// grows can be signalled together. `env` is added to the inherited environment.
pub fn spawn_in_group(
    program: &str,
    args: &[String],
    cwd: &Path,
    env: &[(String, String)],
) -> io::Result<Child> {
    use std::os::unix::process::CommandExt;

    Command::new(program)
        .args(args)
        .current_dir(cwd)
        .envs(env.iter().map(|(key, value)| (key, value)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
}

/// SIGKILL to the process group led by `pid`. A group that is already gone is not an error.
pub fn kill_group(pid: u32) -> io::Result<()> {
    match rustix::process::kill_process_group(pid_from(pid)?, Signal::KILL) {
        Ok(()) | Err(rustix::io::Errno::SRCH) => Ok(()),
        Err(errno) => Err(errno.into()),
    }
}

fn pid_from(pid: u32) -> io::Result<Pid> {
    i32::try_from(pid)
        .ok()
        .and_then(Pid::from_raw)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid process id"))
}

/// Blocks until the child `pid` has exited, without reaping it: the process stays a zombie, so
/// its process-group id cannot be recycled while the caller signals the group.
pub fn wait_exited_without_reaping(pid: u32) -> io::Result<()> {
    let pid = pid_from(pid)?;

    loop {
        match rustix::process::waitid(
            WaitId::Pid(pid),
            WaitIdOptions::EXITED | WaitIdOptions::NOWAIT,
        ) {
            Ok(_) => return Ok(()),
            Err(rustix::io::Errno::INTR) => {}
            Err(errno) => return Err(errno.into()),
        }
    }
}

/// An agent's process group, signalled only while its leader has not been reaped (afterwards the
/// group id may belong to someone else).
#[derive(Debug)]
pub struct AgentGroup {
    pgid: u32,
    reaped: Mutex<bool>,
}

impl AgentGroup {
    pub fn new(leader: u32) -> Self {
        Self {
            pgid: leader,
            reaped: Mutex::new(false),
        }
    }

    /// SIGKILLs the group unless the leader was already reaped.
    pub fn kill(&self) {
        let reaped = self.reaped.lock().unwrap_or_else(PoisonError::into_inner);

        if *reaped {
            return;
        }

        if let Err(error) = kill_group(self.pgid) {
            tracing::warn!(%error, "could not kill the agent's process group");
        }
    }

    /// Runs `reap` (which must wait for the leader) with the lock held, then records the leader
    /// as reaped: a concurrent [`kill`](Self::kill) either signals before the reap or not at all,
    /// never a group id that was already freed.
    pub fn reap<T>(&self, reap: impl FnOnce() -> T) -> T {
        let mut reaped = self.reaped.lock().unwrap_or_else(PoisonError::into_inner);
        let result = reap();

        *reaped = true;

        result
    }
}
