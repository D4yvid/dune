//! Project reservations: hidden while pending, and swept at startup.
#![allow(clippy::unwrap_used)]

use dune_store::Store;
use dune_store::projects::{self, ProjectRow};

fn open_store() -> (Store, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();

    (Store::open(&dir.path().join("dune.db")).unwrap(), dir)
}

fn project(id: &str, name: &str, path: &str) -> ProjectRow {
    ProjectRow {
        path: path.into(),
        name: name.into(),
        id: id.into(),
        settings: String::from("{}"),
        created_at: 1,
    }
}

#[tokio::test]
async fn pending_projects_are_hidden_and_swept() {
    let (store, _dir) = open_store();

    store
        .write(|tx| {
            projects::insert_project(tx, &project("p1", "alpha", "/work/alpha"))?;
            projects::insert_project(tx, &project("p2", "beta", "pending:p2"))
        })
        .await
        .unwrap();

    let reader = store.reader().unwrap();
    let names: Vec<String> = projects::list_projects(&reader)
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect();

    assert_eq!(names, ["alpha"]);
    assert!(projects::get_project(&reader, "p2").unwrap().is_none());
    assert!(projects::get_project(&reader, "p1").unwrap().is_some());

    let swept = store
        .write(projects::delete_pending_projects)
        .await
        .unwrap();

    assert_eq!(swept, 1);
    assert_eq!(
        store
            .write(projects::delete_pending_projects)
            .await
            .unwrap(),
        0
    );
}
