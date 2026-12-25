//! Supervising `dune serve`: run it as the serve user, restart it with a backoff when it exits,
//! and on SIGTERM stop it, kill every holder and return.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal};
use tokio::process::Child;
use tokio::signal::unix::{Signal as Stream, SignalKind, signal};

use crate::Holders;

const FIRST_DELAY: Duration = Duration::from_secs(1);
const MAX_DELAY: Duration = Duration::from_secs(30);
/// Up this long, a run counts as healthy and the backoff starts over.
const HEALTHY_UPTIME: Duration = Duration::from_secs(60);
/// How long serve gets to stop after SIGTERM before it is killed (Docker waits 10 s).
const STOP_GRACE: Duration = Duration::from_secs(8);

/// How `dune serve` is started.
#[derive(Clone, Debug)]
pub struct ServeSpec {
    pub setpriv: PathBuf,
    pub serve_user: String,
    pub dune_bin: PathBuf,
    /// Serve's `HOME`, when set.
    pub data_dir: Option<PathBuf>,
    /// The launcher socket, passed as `--launcher`.
    pub socket: PathBuf,
    /// The arguments after `--` on the launcher's command line.
    pub args: Vec<OsString>,
}

/// `setpriv --reuid <user> --regid <user> --init-groups [env HOME=<data dir>] <dune> serve
/// <args> --launcher <socket>`.
pub fn serve_argv(spec: &ServeSpec) -> Vec<OsString> {
    let user = spec.serve_user.as_str();
    let mut argv: Vec<OsString> = vec![
        spec.setpriv.clone().into(),
        "--reuid".into(),
        user.into(),
        "--regid".into(),
        user.into(),
        "--init-groups".into(),
    ];

    if let Some(data_dir) = &spec.data_dir {
        let mut home = OsString::from("HOME=");

        home.push(data_dir);
        argv.extend(["env".into(), home]);
    }

    argv.extend([spec.dune_bin.clone().into(), "serve".into()]);
    argv.extend(spec.args.iter().cloned());
    argv.extend(["--launcher".into(), spec.socket.clone().into()]);

    argv
}

/// The wait before a restart: 1 s, doubling up to 30 s, back to 1 s after a minute up.
#[derive(Clone, Copy, Debug)]
pub struct Backoff {
    next: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Self { next: FIRST_DELAY }
    }
}

impl Backoff {
    /// The delay before restarting a run that lasted `uptime`.
    pub fn after_exit(&mut self, uptime: Duration) -> Duration {
        if uptime >= HEALTHY_UPTIME {
            self.next = FIRST_DELAY;
        }

        let delay = self.next;

        self.next = (delay * 2).min(MAX_DELAY);

        delay
    }
}

/// SIGTERM or SIGINT, registered before anything is started.
pub struct StopSignal {
    terminate: Stream,
    interrupt: Stream,
}

impl StopSignal {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            terminate: signal(SignalKind::terminate())?,
            interrupt: signal(SignalKind::interrupt())?,
        })
    }

    async fn wait(&mut self) {
        tokio::select! {
            _ = self.terminate.recv() => {}
            _ = self.interrupt.recv() => {}
        }
    }
}

/// Runs serve until a stop signal, restarting it whenever it exits; then kills every holder.
pub async fn run(spec: &ServeSpec, holders: &Holders, stop: &mut StopSignal) {
    let mut backoff = Backoff::default();

    loop {
        let started = Instant::now();

        if run_once(spec, stop).await == Outcome::Stopped {
            break;
        }

        let delay = backoff.after_exit(started.elapsed());

        tracing::warn!(delay_s = delay.as_secs(), "restarting dune serve");

        if stopped_first(tokio::time::sleep(delay), stop).await {
            break;
        }
    }

    tracing::info!("stopping every holder");
    holders.kill_all();
}

#[derive(PartialEq, Eq)]
enum Outcome {
    Exited,
    Stopped,
}

async fn run_once(spec: &ServeSpec, stop: &mut StopSignal) -> Outcome {
    let mut child = match start(spec) {
        Ok(child) => child,
        Err(error) => {
            tracing::error!(%error, "cannot start dune serve");

            return Outcome::Exited;
        }
    };

    let exited = async {
        let status = child.wait().await;

        tracing::warn!(?status, "dune serve exited");
    };

    if stopped_first(exited, stop).await {
        stop_serve(&mut child).await;

        return Outcome::Stopped;
    }

    Outcome::Exited
}

/// Waits for `work` or a stop signal; `true` when the signal came first.
async fn stopped_first(work: impl Future<Output = ()>, stop: &mut StopSignal) -> bool {
    tokio::select! {
        () = work => false,
        () = stop.wait() => true,
    }
}

fn start(spec: &ServeSpec) -> io::Result<Child> {
    let argv = serve_argv(spec);
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| io::Error::other("empty serve command"))?;

    tokio::process::Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .spawn()
}

/// Forwards SIGTERM, then kills serve if it has not exited within the grace period.
async fn stop_serve(child: &mut Child) {
    let pid = child
        .id()
        .and_then(|pid| i32::try_from(pid).ok())
        .and_then(Pid::from_raw);

    if let Some(pid) = pid
        && let Err(error) = rustix::process::kill_process(pid, Signal::TERM)
    {
        tracing::warn!(%error, "cannot forward SIGTERM to dune serve");
    }

    if tokio::time::timeout(STOP_GRACE, child.wait())
        .await
        .is_err()
    {
        tracing::warn!("dune serve did not stop in time; killing it");

        let _ = child.kill().await;
    }
}
