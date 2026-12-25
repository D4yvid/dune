//! Supervising `dune serve`: run it as the serve user, restart it with a backoff when it exits,
//! and on SIGTERM stop it, kill every holder and return.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal};
use tokio::process::Child;
use tokio::signal::unix::{Signal as Stream, SignalKind, signal};

use crate::users::lookup_home;
use crate::{Holders, Pending};

const FIRST_DELAY: Duration = Duration::from_secs(1);
const MAX_DELAY: Duration = Duration::from_secs(30);
/// Up this long, a run counts as healthy and the backoff starts over.
const HEALTHY_UPTIME: Duration = Duration::from_secs(60);
/// How long serve gets to stop after SIGTERM before it is killed (Docker waits 10 s).
const STOP_GRACE: Duration = Duration::from_secs(8);
/// How long shutdown waits for spawns in flight before it kills every holder.
const SPAWN_DRAIN: Duration = Duration::from_secs(5);

/// How `dune serve` is started.
#[derive(Clone, Debug)]
pub struct ServeSpec {
    pub setpriv: PathBuf,
    pub serve_user: String,
    pub dune_bin: PathBuf,
    /// Serve's `HOME`: the data dir, else the serve user's home (see [`serve_home`]).
    pub home: PathBuf,
    /// The launcher socket, passed as `--launcher`.
    pub socket: PathBuf,
    /// The arguments after `--` on the launcher's command line.
    pub args: Vec<OsString>,
}

/// `setpriv --reuid <user> --regid <user> --init-groups env HOME=<home> <dune> serve <args>
/// --launcher <socket>`.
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

    let mut home = OsString::from("HOME=");

    home.push(&spec.home);
    argv.extend(["env".into(), home]);
    argv.extend([spec.dune_bin.clone().into(), "serve".into()]);
    argv.extend(spec.args.iter().cloned());
    argv.extend(["--launcher".into(), spec.socket.clone().into()]);

    argv
}

/// Serve's `HOME`: the data dir when set, else the serve user's home in passwd-format
/// `passwd` (never root's own `HOME`).
pub fn serve_home(data_dir: Option<&Path>, passwd: &str, serve_user: &str) -> Option<PathBuf> {
    data_dir
        .map(Path::to_path_buf)
        .or_else(|| lookup_home(passwd, serve_user))
}

/// The launcher passes `--launcher` to serve itself; one among the serve arguments is refused.
pub fn check_serve_args(args: &[OsString]) -> Result<(), String> {
    let given = args.iter().any(|arg| {
        let arg = arg.to_string_lossy();

        arg == "--launcher" || arg.starts_with("--launcher=")
    });

    if given {
        return Err(
            "do not pass --launcher to dune serve: the launcher sets it to its own socket"
                .to_owned(),
        );
    }

    Ok(())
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
/// As soon as the signal arrives, before serve is stopped, `pending` refuses new spawns and
/// `on_stop` runs (the launcher closes its socket there). Spawns already in flight get up to 5 s
/// to finish, during serve's grace period, before every holder is killed.
pub async fn run(
    spec: &ServeSpec,
    holders: &Holders,
    pending: &Pending,
    stop: &mut StopSignal,
    on_stop: impl FnOnce() + Send,
) {
    let mut on_stop = Some(on_stop);
    let mut announce = || {
        if let Some(on_stop) = on_stop.take() {
            pending.stop();
            on_stop();
        }
    };

    let serve = restart_until_stopped(spec, stop, &mut announce).await;

    shut_down(serve, holders, pending).await;
}

/// Runs serve, restarting it with the backoff, until the stop signal (announced at once).
/// Returns serve when the signal came while it ran, `None` when it came during a backoff.
async fn restart_until_stopped(
    spec: &ServeSpec,
    stop: &mut StopSignal,
    announce: &mut (dyn FnMut() + Send),
) -> Option<Child> {
    let mut backoff = Backoff::default();

    loop {
        let started = Instant::now();

        if let Outcome::Stopped(serve) = run_once(spec, stop, announce).await {
            return Some(serve);
        }

        let delay = backoff.after_exit(started.elapsed());

        tracing::warn!(delay_s = delay.as_secs(), "restarting dune serve");

        if stopped_first(tokio::time::sleep(delay), stop).await {
            announce();

            return None;
        }
    }
}

/// Stops serve and, meanwhile, lets a spawn accepted before the stop finish forking its holder
/// (bounded), so `kill_all` sees that holder too. Both fit in Docker's 10 s stop timeout.
async fn shut_down(serve: Option<Child>, holders: &Holders, pending: &Pending) {
    let stopped = async {
        if let Some(mut serve) = serve {
            stop_serve(&mut serve).await;
        }
    };

    tokio::join!(stopped, drain(pending));
    tracing::info!("stopping every holder");
    holders.kill_all();
}

async fn drain(pending: &Pending) {
    if !pending.wait_idle(SPAWN_DRAIN).await {
        tracing::warn!("a holder spawn was still in flight at shutdown");
    }
}

enum Outcome {
    Exited,
    /// The stop signal came while serve ran; serve is still running.
    Stopped(Child),
}

async fn run_once(
    spec: &ServeSpec,
    stop: &mut StopSignal,
    announce: &mut (dyn FnMut() + Send),
) -> Outcome {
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
        announce();

        return Outcome::Stopped(child);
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

#[cfg(test)]
#[path = "supervise_tests.rs"]
mod tests;
