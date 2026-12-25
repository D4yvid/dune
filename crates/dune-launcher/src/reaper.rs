//! The holder process: forked on a thread that lives as long as it, reaped there, and polled
//! until its socket accepts.

use std::io;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Command, ExitStatus};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use dune_acp::process::{AgentGroup, wait_exited_without_reaping};

use crate::Holders;

const POLL: Duration = Duration::from_millis(50);
pub const READY_TIMEOUT: Duration = Duration::from_secs(10);

/// A started holder: its group stays safe to kill until `exited` gets its status.
pub struct Holder {
    pub pid: u32,
    pub group: Arc<AgentGroup>,
    pub exited: Receiver<ExitStatus>,
}

/// Forks the holder on a thread that then waits for it and reaps it. `bwrap --die-with-parent`
/// sets a parent-death signal, which Linux sends when the forking *thread* exits, so that thread
/// must live exactly as long as the holder (a runtime worker would not).
pub fn start(mut command: Command, holders: &Holders) -> io::Result<Holder> {
    let (started, on_start) = mpsc::channel();
    let (sender, exited) = mpsc::channel();
    let registry = holders.clone();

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

            registry.insert(pid, Arc::clone(&group));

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
    TimedOut,
}

/// Polls every 50 ms, for up to 10 s, until the socket accepts or the holder exits.
pub fn wait_ready(socket: &Path, exited: &Receiver<ExitStatus>) -> Ready {
    let deadline = Instant::now() + READY_TIMEOUT;

    while Instant::now() < deadline {
        match exited.try_recv() {
            Ok(status) => return Ready::Exited(status),
            Err(TryRecvError::Disconnected) => return Ready::Exited(ExitStatus::default()),
            Err(TryRecvError::Empty) => {}
        }

        if UnixStream::connect(socket).is_ok() {
            return Ready::Listening;
        }

        std::thread::sleep(POLL);
    }

    Ready::TimedOut
}
