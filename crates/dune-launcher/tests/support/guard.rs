//! Repo-configured programs that leave a marker when they run, for the guard tests; the
//! scenarios themselves are `dune_launcher::guard_check`, shared with the daemon.

use std::path::Path;

use dune_launcher::Context;
#[allow(unused_imports)]
pub use dune_launcher::guard_check::{quiet, ran};

use super::repo::repo;

/// Configures the drivers `evil` and `inner` of `demo` to leave markers in `dir` when they run.
pub fn plant_drivers(ctx: &Context, dir: &Path) {
    dune_launcher::guard_check::plant_drivers(&repo(ctx), dir);
}
