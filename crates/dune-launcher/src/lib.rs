//! The privileged launcher (`dune launcher`), the only process that runs as root.
//!
//! It supervises `dune serve` (run as the serve user) and, over a Unix socket only that user
//! may use, spawns session holders as the agent user inside a bubblewrap sandbox and creates,
//! clones and imports projects. The policy, the sandbox arguments, the wire format and the
//! command lines are pure and tested without root; what needs root is kept thin.

use std::path::PathBuf;

pub mod client;
pub mod delete;
pub mod engines;
pub mod envs;
#[cfg(feature = "test-support")]
pub mod guard_check;
pub mod holder;
pub mod policy;
pub mod projects;
pub mod protocol;
pub mod sandbox;
pub mod sandboxed;
pub mod server;
pub mod spawn;
pub mod supervise;
pub mod tail;
pub mod users;
pub mod worktrees;

mod fsdirs;
mod fsremove;
mod gitargs;
mod holders;
mod reaper;
mod serve_spec;
mod start;

pub use engines::EngineSlot;
pub use fsdirs::read_small;
pub use fsremove::remove_tree;
pub use holders::{Holders, Pending};
pub use start::{LauncherConfig, run};

/// A user, with its primary group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub name: String,
    pub uid: u32,
    pub gid: u32,
}

/// What the request handlers need, resolved once at start.
#[derive(Debug)]
pub struct Context {
    /// Projects live directly inside it (`/work`).
    pub projects_root: PathBuf,
    /// The agent user's real home; inside a sandbox it is a fresh tmpfs.
    pub agent_home: PathBuf,
    /// The dune binary: the holder, and what `engine_argv[0] == "dune"` means.
    pub dune_bin: PathBuf,
    /// The folder of the daemon's MCP socket; agents see it read-only.
    pub mcp_dir: PathBuf,
    pub agent: Identity,
    /// The user `dune serve` runs as: the only allowed peer, and the group of session dirs.
    pub serve: Identity,
    pub setpriv: PathBuf,
    pub bwrap: PathBuf,
    /// `sh` and `git` for project commands, resolved at start from root's `PATH`: commands
    /// outside the sandbox never resolve tools through the agent's own Nix profile.
    pub sh: PathBuf,
    pub git: PathBuf,
    pub holders: Holders,
    pub pending: Pending,
    /// `nix`, resolved at start from root's `PATH`.
    pub nix: PathBuf,
    /// The pinned nixpkgs every Nix command uses (`github:NixOS/nixpkgs/<revision>`).
    pub nixpkgs: String,
    /// Where Nix keeps its profiles (`/nix/var/nix/profiles`).
    pub profiles_root: PathBuf,
    /// One engine operation runs at a time.
    pub engine_slot: EngineSlot,
    /// The links to the projects' built package sets; only root writes there.
    pub envs_dir: PathBuf,
}
