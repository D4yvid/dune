// Adapted from moe (crates/moe-adapters/src/lib.rs), AGPL-3.0-only.
//! Adapters that make harnesses without native ACP speak ACP on stdio (`dune acp <engine>`),
//! and the scripted fake agent that drives every later test.
//!
//! Everything here is blocking std I/O: one thread reads stdin, backends spawn their own
//! reader threads.

mod acp_out;
mod backend;
mod blocks;
mod child;
mod claude;
mod codex;
mod fake;
mod fake_script;
mod launch;
mod lines;
mod mcp_config;
mod mcp_label;
mod serve;
mod which;

use std::str::FromStr;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub use acp_out::{AcpOut, permission_options};
pub use backend::{Backend, Choice, Done};
pub use blocks::block_text;
pub use launch::EngineExit;
pub use mcp_config::McpServer;
pub use serve::{ServeOptions, serve, serve_with};

#[derive(Debug, thiserror::Error)]
pub enum AdapterError {
    #[error("unknown adapter {0} (expected claude, codex or fake)")]
    Unknown(String),
    /// The engine binary is not on the search path (`dune acp` exits with status 127).
    #[error("not found: {0}")]
    NotFound(&'static str),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Backend(String),
}

/// Which engine `dune acp` speaks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdapterKind {
    Claude,
    Codex,
    Fake,
}

impl AdapterKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Fake => "fake",
        }
    }
}

impl FromStr for AdapterKind {
    type Err = AdapterError;

    fn from_str(name: &str) -> Result<Self, AdapterError> {
        match name {
            "claude" => Ok(Self::Claude),
            "codex" => Ok(Self::Codex),
            "fake" => Ok(Self::Fake),
            other => Err(AdapterError::Unknown(other.to_owned())),
        }
    }
}

/// Locks a mutex, taking the data back when another thread panicked holding it.
pub(crate) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
