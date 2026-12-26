//! Editing and reading the store of a parked daemon, for the quota restart tests.
#![allow(dead_code, clippy::unwrap_used)]

use super::restart_env::Parked;

async fn open_store(parked: &Parked) -> dune_store::Store {
    dune_store::Store::open(&parked.dir.path().join("dune.db")).unwrap()
}

/// Removes the account's stored sleep (the daemon is not running).
pub async fn forget_sleep(parked: &Parked, engine: &str, account: &str) {
    let (engine, account) = (engine.to_owned(), account.to_owned());

    open_store(parked)
        .await
        .write(move |tx| dune_store::sleeps::clear_sleep(tx, &engine, &account))
        .await
        .unwrap();
}

/// Stores the session as `idle` with the cut mark (the daemon is not running).
pub async fn mark_idle_and_cut(parked: &Parked, id: &str) {
    let id = id.to_owned();

    open_store(parked)
        .await
        .write(move |tx| {
            dune_store::sessions::set_state(tx, &id, "idle", None, 1)?;
            dune_store::sessions::set_cut(tx, &id, true)
        })
        .await
        .unwrap();
}

/// Whether the stored session carries the cut mark (the daemon is not running).
pub async fn cut_of(parked: &Parked, id: &str) -> bool {
    let store = open_store(parked).await;

    dune_store::sessions::get_session(&store.reader().unwrap(), id)
        .unwrap()
        .unwrap()
        .cut
}

/// Stores a sleep of the account and the cut mark of the session (the daemon is not running).
pub async fn sleep_and_cut(parked: &Parked, id: &str, until: u64) {
    let id = id.to_owned();

    open_store(parked)
        .await
        .write(move |tx| {
            let sleep = dune_store::sleeps::SleepRow {
                engine: "acp-command".to_owned(),
                account: "default".to_owned(),
                until,
                reason: "test".to_owned(),
                started_at: 1,
            };

            dune_store::sleeps::put_sleep(tx, &sleep)?;
            dune_store::sessions::set_cut(tx, &id, true)
        })
        .await
        .unwrap();
}
