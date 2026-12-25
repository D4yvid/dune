//! Running agents: the spawner backends, the project and profile commands, and the session
//! manager.

mod connect;
mod direct;
mod direct_run;
mod events;
mod ids;
pub mod instructions;
mod launcher;
mod lifecycle;
pub(crate) mod manager;
mod message;
mod persist;
pub mod profiles;
pub(crate) mod projects;
mod report;
mod seed;
mod session;
mod spawner;
mod turn;

pub use direct::DirectSpawner;
pub use launcher::LauncherSpawner;
pub use spawner::{HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner};
