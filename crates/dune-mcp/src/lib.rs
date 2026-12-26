//! The dune MCP server: a stdio JSON-RPC server that the engine starts inside the
//! agent's sandbox, so its file tools see exactly what the agent sees.

mod bridge;
pub mod git;
mod lines;
mod paths;
mod protocol;
mod server;
mod tools;

use std::path::PathBuf;

pub use bridge::Bridge;
pub use paths::{open_beneath, resolve};
pub use server::serve;
pub use tools::{manual, work_sync_with};

/// Default and maximum number of `search` matches.
pub const SEARCH_DEFAULT: usize = 100;
pub const SEARCH_MAX: usize = 500;
/// Largest `search` answer body, in bytes.
pub const SEARCH_BYTES: usize = 256 * 1024;
/// Default and maximum number of `find_files` paths.
pub const FIND_DEFAULT: usize = 200;
pub const FIND_MAX: usize = 1000;
/// Largest `find_files` answer body, in bytes.
pub const FIND_BYTES: usize = 256 * 1024;
/// Default and maximum number of `read_range` lines.
pub const READ_DEFAULT: usize = 200;
pub const READ_MAX: usize = 2000;
/// Longest line shown, in characters.
pub const LINE_CHARS: usize = 300;
/// Most context lines around a match.
pub const CONTEXT_MAX: usize = 5;

/// What a tool call can use.
pub struct ToolContext {
    /// The work dir, which every path is relative to.
    pub root: PathBuf,
    /// The branch a worktree session merges from (`DUNE_BASE_BRANCH`).
    pub base: Option<String>,
    /// The connection to the daemon, when this session has one.
    pub bridge: Option<Bridge>,
}

#[derive(Debug, thiserror::Error)]
pub enum McpError {
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("bridge: {0}")]
    Bridge(String),
}
