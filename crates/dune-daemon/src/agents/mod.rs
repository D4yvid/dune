//! Running agents: the spawner backends, the project and profile commands, and the session
//! manager.

#[cfg(test)]
mod admit_tests;
mod cancel;
mod connect;
#[cfg(test)]
mod connect_tests;
mod delete;
mod delete_mark;
mod direct;
mod direct_fs;
mod direct_git;
#[cfg(test)]
mod direct_guard_tests;
mod direct_impl;
mod direct_run;
mod direct_work;
mod dispatch;
mod engine_info;
mod engine_progress;
pub(crate) mod engines;
mod env_locks;
mod env_refresh;
pub(crate) mod envs;
#[cfg(test)]
mod envs_tests;
mod events;
mod holder_pids;
mod ids;
pub mod init;
pub mod instructions;
mod launcher;
mod launcher_envs;
mod lifecycle;
pub(crate) mod manager;
pub mod mcp_server;
mod mcp_token;
mod merge_mark;
mod outbox;

mod message;
#[cfg(test)]
mod null_spawner;
mod ops;
mod persist;
mod plan;
pub mod profiles;
pub(crate) mod projects;
mod queue;
mod reattach;
mod report;
mod revive;
mod routes;
mod seed;
mod session;
mod sleep;
mod spawner;
mod starts;
mod stored;
mod turn;
mod turn_end;
mod wake;
mod worktree;

pub use direct::DirectSpawner;
pub(crate) use env_locks::EnvLocks;
pub use launcher::LauncherSpawner;
pub use manager::{SessionManager, SessionTimings};
pub(crate) use revive::reattach_all;
pub use spawner::{
    EngineAction, EngineProgress, HolderHandle, HolderRequest, MergeOutcome, SpawnError,
    SpawnFuture, Spawner, WorktreeHandle,
};
pub(crate) use wake::wake_session;
