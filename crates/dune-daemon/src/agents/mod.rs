//! Running agents: the spawner backends, the project and profile commands, and the session
//! manager.

mod connect;
mod direct;
mod direct_run;
mod events;
mod holder_pids;
mod ids;
pub mod instructions;
mod launcher;
mod lifecycle;
pub(crate) mod manager;
mod outbox;

mod message;
mod ops;
mod persist;
pub mod profiles;
pub(crate) mod projects;
mod queue;
mod reattach;
mod report;
mod seed;
mod session;
mod spawner;
mod turn;

pub use direct::DirectSpawner;
pub use launcher::LauncherSpawner;
pub use manager::{SessionManager, SessionTimings};
pub(crate) use reattach::reattach_all;
pub use spawner::{HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner};
