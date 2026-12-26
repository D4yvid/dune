#![allow(clippy::unwrap_used)]

use dune_store::init_runs::{self, InitRunRow};
use dune_store::projects::{self, ProjectRow};
use dune_store::{Store, StoreError};

async fn store_with_project() -> (Store, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();

    store
        .write(|tx| {
            projects::insert_project(
                tx,
                &ProjectRow {
                    id: "p1".into(),
                    name: "alpha".into(),
                    path: "/work/alpha".into(),
                    created_at: 1,
                    settings: "{}".into(),
                },
            )
        })
        .await
        .unwrap();

    (store, dir)
}

fn run(id: &str, phase: &str) -> InitRunRow {
    InitRunRow {
        id: id.into(),
        project_id: "p1".into(),
        coordinator_session: "s1".into(),
        phase: phase.into(),
        specialists: "[]".into(),
        role_profiles: "{}".into(),
        note: String::new(),
        created_at: 10,
        updated_at: 10,
    }
}

#[tokio::test]
async fn an_init_run_is_stored_updated_and_listed_unfinished() {
    let (store, _dir) = store_with_project().await;

    store
        .write(|tx| init_runs::insert_run(tx, &run("r1", "coordinating")))
        .await
        .unwrap();
    let mut next = run("r1", "specialists");

    next.specialists = "[{\"role\":\"architect\"}]".into();
    next.note = "dropped wizard".into();
    next.role_profiles = "ignored".into();
    next.updated_at = 20;

    let update = next.clone();

    store
        .write(move |tx| init_runs::update_run(tx, &update))
        .await
        .unwrap();

    let reader = store.reader().unwrap();
    let found = init_runs::get_run(&reader, "r1").unwrap().unwrap();

    assert_eq!(found.phase, "specialists");
    assert_eq!(found.specialists, "[{\"role\":\"architect\"}]");
    assert_eq!(found.note, "dropped wizard");
    // Only the phase, the specialists, the note and the time change.
    assert_eq!(found.role_profiles, "{}");
    assert_eq!((found.created_at, found.updated_at), (10, 20));
    assert_eq!(init_runs::list_unfinished(&reader).unwrap(), vec![found]);
    assert_eq!(
        init_runs::active_for_project(&reader, "p1")
            .unwrap()
            .map(|row| row.id),
        Some("r1".to_owned())
    );

    let mut finished = run("r1", "done");

    finished.updated_at = 30;

    store
        .write(move |tx| init_runs::update_run(tx, &finished))
        .await
        .unwrap();

    let reader = store.reader().unwrap();

    assert!(init_runs::list_unfinished(&reader).unwrap().is_empty());
    assert_eq!(init_runs::active_for_project(&reader, "p1").unwrap(), None);
}

#[tokio::test]
async fn a_second_active_run_for_a_project_is_a_conflict_but_a_finished_one_is_not() {
    let (store, _dir) = store_with_project().await;

    store
        .write(|tx| init_runs::insert_run(tx, &run("r1", "failed")))
        .await
        .unwrap();
    store
        .write(|tx| init_runs::insert_run(tx, &run("r2", "finishing")))
        .await
        .unwrap();

    let second = store
        .write(|tx| init_runs::insert_run(tx, &run("r3", "coordinating")))
        .await;

    assert!(matches!(second, Err(StoreError::Conflict)));
}

#[tokio::test]
async fn updating_a_missing_run_is_not_found() {
    let (store, _dir) = store_with_project().await;
    let updated = store
        .write(|tx| init_runs::update_run(tx, &run("nope", "done")))
        .await;

    assert!(matches!(updated, Err(StoreError::NotFound)));
}
