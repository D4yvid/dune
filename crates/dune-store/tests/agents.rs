#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_store::profiles::{self, ProfileRow};
use dune_store::projects::{self, ProjectRow};
use dune_store::sessions::{self, SessionRow};
use dune_store::{Store, StoreError};

fn open_store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();

    (dir, store)
}

fn project(id: &str, name: &str, path: &str) -> ProjectRow {
    ProjectRow {
        id: id.into(),
        name: name.into(),
        path: path.into(),
        created_at: 10,
        settings: "{}".into(),
    }
}

fn profile(id: &str, name: &str) -> ProfileRow {
    ProfileRow {
        id: id.into(),
        name: name.into(),
        engine: "claude".into(),
        account: "main".into(),
        model: Some("opus".into()),
        command: Some(r#"["acp","--x"]"#.into()),
        created_at: 11,
    }
}

fn session(id: &str, project_id: Option<&str>) -> SessionRow {
    SessionRow {
        id: id.into(),
        project_id: project_id.map(Into::into),
        profile_id: "pr1".into(),
        title: "first".into(),
        state: "idle".into(),
        error: None,
        acp_session_id: None,
        resume_token: None,
        holder_socket: None,
        last_applied_seq: 0,
        created_at: 12,
        updated_at: 12,
    }
}

async fn seeded() -> (tempfile::TempDir, Store) {
    let (dir, store) = open_store();

    store
        .write(|tx| {
            projects::insert_project(tx, &project("p1", "alpha", "/work/alpha"))?;
            profiles::insert_profile(tx, &profile("pr1", "default"))
        })
        .await
        .unwrap();

    (dir, store)
}

#[tokio::test]
async fn project_round_trips() {
    let (_dir, store) = seeded().await;
    let reader = store.reader().unwrap();

    assert_eq!(
        projects::get_project(&reader, "p1").unwrap(),
        Some(project("p1", "alpha", "/work/alpha"))
    );
    assert_eq!(projects::get_project(&reader, "zz").unwrap(), None);
    assert_eq!(projects::list_projects(&reader).unwrap().len(), 1);
}

#[tokio::test]
async fn duplicate_project_name_or_path_is_a_conflict() {
    let (_dir, store) = seeded().await;

    let same_name = store
        .write(|tx| projects::insert_project(tx, &project("p2", "alpha", "/work/b")))
        .await;
    let same_path = store
        .write(|tx| projects::insert_project(tx, &project("p3", "beta", "/work/alpha")))
        .await;

    assert!(matches!(same_name, Err(StoreError::Conflict)));
    assert!(matches!(same_path, Err(StoreError::Conflict)));
}

#[tokio::test]
async fn profile_round_trips_and_rejects_duplicate_name() {
    let (_dir, store) = seeded().await;
    let reader = store.reader().unwrap();

    assert_eq!(
        profiles::get_profile(&reader, "pr1").unwrap(),
        Some(profile("pr1", "default"))
    );
    assert_eq!(profiles::list_profiles(&reader).unwrap().len(), 1);

    let dup = store
        .write(|tx| profiles::insert_profile(tx, &profile("pr2", "default")))
        .await;

    assert!(matches!(dup, Err(StoreError::Conflict)));
}

#[tokio::test]
async fn session_round_trips_and_lists_by_project() {
    let (_dir, store) = seeded().await;

    store
        .write(|tx| {
            sessions::insert_session(tx, &session("s1", Some("p1")))?;
            sessions::insert_session(tx, &session("s2", None))
        })
        .await
        .unwrap();

    let reader = store.reader().unwrap();

    assert_eq!(
        sessions::get_session(&reader, "s1").unwrap(),
        Some(session("s1", Some("p1")))
    );
    assert_eq!(sessions::list_sessions(&reader, None).unwrap().len(), 2);

    let scoped = sessions::list_sessions(&reader, Some("p1")).unwrap();

    assert_eq!(scoped.len(), 1);
    assert_eq!(scoped[0].id, "s1");
}

#[tokio::test]
async fn duplicate_session_id_is_a_conflict() {
    let (_dir, store) = seeded().await;

    store
        .write(|tx| sessions::insert_session(tx, &session("s1", None)))
        .await
        .unwrap();

    let again = store
        .write(|tx| sessions::insert_session(tx, &session("s1", None)))
        .await;

    assert!(matches!(again, Err(StoreError::Conflict)));
}

#[tokio::test]
async fn unknown_profile_or_project_is_a_foreign_key_error_not_a_conflict() {
    let (_dir, store) = seeded().await;
    let mut bad_profile = session("s1", None);
    let bad_project = session("s2", Some("missing"));

    bad_profile.profile_id = "missing".into();

    let by_profile = store
        .write(move |tx| sessions::insert_session(tx, &bad_profile))
        .await;
    let by_project = store
        .write(move |tx| sessions::insert_session(tx, &bad_project))
        .await;

    assert!(matches!(by_profile, Err(StoreError::Sqlite(_))));
    assert!(matches!(by_project, Err(StoreError::Sqlite(_))));
}

#[tokio::test]
async fn state_connection_and_title_updates_apply() {
    let (_dir, store) = seeded().await;

    store
        .write(|tx| {
            sessions::insert_session(tx, &session("s1", Some("p1")))?;
            sessions::set_state(tx, "s1", "error", Some("boom"), 20)?;
            sessions::set_connection(tx, "s1", "acp-1", Some("tok"), "/run/h.sock", 21)?;
            sessions::set_title(tx, "s1", "renamed", 22)
        })
        .await
        .unwrap();

    let row = sessions::get_session(&store.reader().unwrap(), "s1")
        .unwrap()
        .unwrap();

    assert_eq!(row.state, "error");
    assert_eq!(row.error.as_deref(), Some("boom"));
    assert_eq!(row.acp_session_id.as_deref(), Some("acp-1"));
    assert_eq!(row.resume_token.as_deref(), Some("tok"));
    assert_eq!(row.holder_socket.as_deref(), Some("/run/h.sock"));
    assert_eq!(row.title, "renamed");
    assert_eq!(row.updated_at, 22);
}

#[tokio::test]
async fn updating_a_missing_session_is_not_found() {
    let (_dir, store) = seeded().await;

    let result = store
        .write(|tx| sessions::set_state(tx, "nope", "idle", None, 1))
        .await;

    assert!(matches!(result, Err(StoreError::NotFound)));
}

#[tokio::test]
async fn a_project_path_can_be_set_and_a_project_deleted() {
    let (_dir, store) = open_store();

    store
        .write(|tx| projects::insert_project(tx, &project("p1", "alpha", "pending:p1")))
        .await
        .unwrap();
    store
        .write(|tx| projects::set_project_path(tx, "p1", "/work/alpha"))
        .await
        .unwrap();

    let found = projects::get_project(&store.reader().unwrap(), "p1").unwrap();

    assert_eq!(found.unwrap().path, "/work/alpha");
    assert!(matches!(
        store
            .write(|tx| projects::set_project_path(tx, "nope", "/x"))
            .await,
        Err(StoreError::NotFound)
    ));

    store
        .write(|tx| projects::delete_project(tx, "p1"))
        .await
        .unwrap();

    assert!(
        projects::list_projects(&store.reader().unwrap())
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn session_counts_group_by_project_and_state() {
    let (_dir, store) = seeded().await;

    store
        .write(|tx| {
            for (id, state) in [("s1", "working"), ("s2", "working"), ("s3", "idle")] {
                let mut row = session(id, Some("p1"));

                row.state = state.into();
                sessions::insert_session(tx, &row)?;
            }

            sessions::insert_session(tx, &session("s4", None))
        })
        .await
        .unwrap();

    let mut counts = sessions::count_by_project_and_state(&store.reader().unwrap()).unwrap();

    counts.sort();

    assert_eq!(
        counts,
        [
            ("p1".to_owned(), "idle".to_owned(), 1),
            ("p1".to_owned(), "working".to_owned(), 2)
        ]
    );
}

#[tokio::test]
async fn the_connection_time_is_kept_apart_from_other_updates() {
    let (_dir, store) = seeded().await;

    store
        .write(|tx| {
            sessions::insert_session(tx, &session("s1", None))?;
            sessions::set_connected_at(tx, "s1", 40)?;
            sessions::set_connection(tx, "s1", "acp-1", Some("tok"), "/run/h.sock", 50)
        })
        .await
        .unwrap();

    let read = store.reader().unwrap();

    assert_eq!(sessions::connected_at(&read, "s1").unwrap(), Some(40));
    assert_eq!(sessions::connected_at(&read, "nope").unwrap(), None);
}
