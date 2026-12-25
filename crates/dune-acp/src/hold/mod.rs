// Adapted from moe (crates/moe-acp/src/hold.rs), AGPL-3.0-only.
//! Detached agent holder ("dtach for ACP"): one `dune hold` process per agent session owns the
//! agent, journals its stdout with sequence numbers in RAM and replays to whichever daemon
//! attaches over a Unix socket, so the daemon can restart without killing the agent.
//!
//! Access control, in two layers: the socket's file mode (0660) with its directory, set up by the
//! spawner, and `HoldConfig::client_uid`, which closes any peer whose uid (read with
//! `SO_PEERCRED`) differs before a byte is read from it.
//!
//! Agent lines are forwarded as UTF-8: invalid bytes become U+FFFD, and the line cap applies to
//! the converted size.

mod accept;
mod conn;
mod journal;
pub mod lines;
pub mod protocol;
mod serve;
mod socket;
mod state;
mod watch;

use std::path::PathBuf;
use std::time::Duration;

pub use serve::{run, run_with};

pub const JOURNAL_CAP_BYTES: usize = 64 << 20;
pub const LINE_CAP_BYTES: usize = 8 << 20;
/// An agent nobody is attached to and that said nothing for this long is stopped
/// (`DUNE_HOLD_IDLE_TTL`, seconds, overrides it).
pub const IDLE_TTL: Duration = Duration::from_secs(7200);
/// How long a holder whose agent exited waits for a daemon to collect the exit notice.
pub const EXIT_GRACE: Duration = Duration::from_secs(600);
pub const CLIENT_WRITE_TIMEOUT: Duration = Duration::from_secs(5);
/// After the agent exits, how long its stdout gets to reach EOF before the exit is delivered.
pub const STDOUT_DRAIN: Duration = Duration::from_secs(2);
pub const HOLD_PROTOCOL: u32 = 1;
/// The socket's file name inside the holder's directory.
pub const SOCKET_NAME: &str = "hold.sock";
/// The longest stderr tail sent with the exit frame.
pub const STDERR_TAIL_BYTES: usize = 4000;

#[derive(Debug, thiserror::Error)]
pub enum HoldError {
    #[error("holder io: {0}")]
    Io(#[from] std::io::Error),
    #[error("cannot start thread {name}: {source}")]
    Thread {
        name: &'static str,
        source: std::io::Error,
    },
    #[error("{} already has a holder", .0.display())]
    AlreadyHeld(PathBuf),
    #[error("{} exists and is not a socket", .0.display())]
    NotSocket(PathBuf),
    #[error("socket {} vanished right after binding", .0.display())]
    Socket(PathBuf),
    #[error("cannot start the agent {program}: {source}")]
    Spawn {
        program: String,
        source: std::io::Error,
    },
    #[error("the agent has no {0} pipe")]
    Pipe(&'static str),
}

/// `dune hold --session ID --dir DIR --cwd CWD -- PROGRAM [ARGS...]`
#[derive(Clone, Debug)]
pub struct HoldArgs {
    pub session: String,
    /// Holds `hold.sock`.
    pub dir: PathBuf,
    /// The agent's working directory.
    pub cwd: PathBuf,
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct HoldConfig {
    pub journal_cap: usize,
    pub idle_ttl: Duration,
    pub grace: Duration,
    /// Serve only peers with this uid; `None` serves anyone who can reach the socket.
    pub client_uid: Option<u32>,
}

impl Default for HoldConfig {
    fn default() -> Self {
        Self {
            journal_cap: JOURNAL_CAP_BYTES,
            idle_ttl: IDLE_TTL,
            grace: EXIT_GRACE,
            client_uid: None,
        }
    }
}

impl HoldConfig {
    /// The defaults, with `DUNE_HOLD_IDLE_TTL` (seconds) and `DUNE_HOLD_JOURNAL_CAP` (bytes).
    pub fn from_env() -> Self {
        let number = |name: &str| {
            std::env::var(name)
                .ok()
                .and_then(|raw| raw.parse::<u64>().ok())
        };

        let defaults = Self::default();

        Self {
            journal_cap: number("DUNE_HOLD_JOURNAL_CAP")
                .and_then(|cap| usize::try_from(cap).ok())
                .unwrap_or(defaults.journal_cap),
            idle_ttl: number("DUNE_HOLD_IDLE_TTL").map_or(defaults.idle_ttl, Duration::from_secs),
            grace: defaults.grace,
            client_uid: None,
        }
    }
}

/// Starts a named thread; the failure is an error, not a panic.
fn spawn_thread(name: &'static str, body: impl FnOnce() + Send + 'static) -> Result<(), HoldError> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(body)
        .map(drop)
        .map_err(|source| HoldError::Thread { name, source })
}
