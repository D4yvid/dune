//! The cleanup calls a start makes are bounded by the spawner's own limits.

use std::time::Duration;

use super::connect::delete_session;
use super::null_spawner::NullSpawner;

#[tokio::test(start_paused = true)]
async fn a_late_delete_is_not_cut_off_at_the_kill_limit() {
    let spawner = NullSpawner {
        delete_takes: Duration::from_secs(10),
        ..NullSpawner::default()
    };

    delete_session(&spawner, "s_1", (Some("alpha"), Some("main"))).await;

    assert!(spawner.deleted());
}
