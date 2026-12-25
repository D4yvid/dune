//! A project name reserved by a daemon that died is released at the next start.
#![allow(clippy::unwrap_used)]

mod support;

use dune_store::{Store, projects};

#[tokio::test]
async fn serve_sweeps_leftover_reservations_at_start() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("dune.db");
    let store = Store::open(&db).unwrap();

    store
        .write(|tx| {
            let row = projects::ProjectRow {
                id: "p_dead".to_owned(),
                name: "ghost".to_owned(),
                path: "pending:p_dead".to_owned(),
                created_at: 1,
                settings: "{}".to_owned(),
            };

            projects::insert_project(tx, &row)
        })
        .await
        .unwrap();
    drop(store);

    let config = support::test_config(dir.path().to_owned(), false, Default::default());
    let bound = dune_daemon::server::start(config, std::future::ready(()))
        .await
        .unwrap();

    bound.serve.await.unwrap();

    let store = Store::open(&db).unwrap();
    let left = store
        .write(projects::delete_pending_projects)
        .await
        .unwrap();

    assert_eq!(left, 0);
}
