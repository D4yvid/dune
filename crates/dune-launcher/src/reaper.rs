//! The holder process: forked and reaped on a thread of its own, and polled until its socket
//! accepts.

use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use dune_acp::process::{AgentGroup, wait_exited_without_reaping};

use crate::Holders;
use crate::fsdirs::is_socket;

const POLL: Duration = Duration::from_millis(50);
pub const READY_TIMEOUT: Duration = Duration::from_secs(10);

/// A started holder: its group stays safe to kill until `exited` gets its status.
pub struct Holder {
    pub pid: u32,
    pub group: Arc<AgentGroup>,
    pub exited: Receiver<ExitStatus>,
}

/// Forks the holder on the thread that then waits for it and reaps it, so the `Child` never
/// crosses threads. No parent-death signal ties the holder to that thread (bwrap and its
/// `--die-with-parent` run under the holder), so a holder outlives whoever asked for it.
pub fn start(mut command: Command, holders: &Holders, session: &str) -> io::Result<Holder> {
    let (started, on_start) = mpsc::channel();
    let (sender, exited) = mpsc::channel();
    let registry = holders.clone();
    let session = session.to_owned();

    std::thread::Builder::new()
        .name("holder".to_owned())
        .spawn(move || {
            let mut child = match command.spawn() {
                Ok(child) => child,
                Err(error) => {
                    let _ = started.send(Err(error));

                    return;
                }
            };

            let pid = child.id();
            let group = Arc::new(AgentGroup::new(pid));

            registry.insert(pid, &session, Arc::clone(&group));

            let _ = started.send(Ok((pid, Arc::clone(&group))));

            if let Err(error) = wait_exited_without_reaping(pid) {
                tracing::warn!(pid, %error, "cannot wait for a holder");
            }

            let status = group.reap(|| child.wait());

            registry.remove(pid);

            if let Ok(status) = status {
                tracing::info!(pid, %status, "holder exited");

                let _ = sender.send(status);
            }
        })?;

    let (pid, group) = on_start
        .recv()
        .map_err(|_| io::Error::other("the holder thread ended early"))??;

    Ok(Holder { pid, group, exited })
}

pub enum Ready {
    Listening,
    Exited(ExitStatus),
    /// The reaper ended without an exit status (waiting for the holder failed).
    Lost,
    TimedOut,
}

/// Polls every 50 ms, for up to 10 s, until `name` in the session dir accepts or the holder
/// exits. Root connects only to a real socket there, never through a symlink.
pub fn wait_ready(
    dir: &OwnedFd,
    name: &str,
    socket: &Path,
    exited: &Receiver<ExitStatus>,
) -> Ready {
    let deadline = Instant::now() + READY_TIMEOUT;

    while Instant::now() < deadline {
        match exited.try_recv() {
            Ok(status) => return Ready::Exited(status),
            Err(TryRecvError::Disconnected) => return Ready::Lost,
            Err(TryRecvError::Empty) => {}
        }

        if is_socket(dir, name) && UnixStream::connect(socket).is_ok() {
            return Ready::Listening;
        }

        std::thread::sleep(POLL);
    }

    Ready::TimedOut
}
