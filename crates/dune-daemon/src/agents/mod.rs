//! Running agents: the spawner backends and the project commands built on them.

mod direct;
mod direct_run;
mod launcher;
mod message;
pub mod profiles;
pub(crate) mod projects;
mod spawner;

pub use direct::DirectSpawner;
pub use launcher::LauncherSpawner;
pub use spawner::{HolderHandle, HolderRequest, SpawnError, SpawnFuture, Spawner};
