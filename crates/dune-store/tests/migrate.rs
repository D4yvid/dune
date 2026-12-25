#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_store::{SCHEMA_VERSION, Store, StoreError};
use rusqlite::Connection;

fn user_version(path: &std::path::Path) -> u32 {
    let conn = Connection::open(path).unwrap();

    conn.pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap()
}

#[test]
fn fresh_database_reaches_schema_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");

    let store = Store::open(&path).unwrap();
    drop(store);

    assert_eq!(user_version(&path), SCHEMA_VERSION);
}

#[test]
fn reopen_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");

    drop(Store::open(&path).unwrap());
    drop(Store::open(&path).unwrap());

    assert_eq!(user_version(&path), SCHEMA_VERSION);
    assert!(!dir.path().join("dune.db.bak-v1").exists());
}

#[test]
fn newer_schema_refuses_to_open_and_leaves_file_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let conn = Connection::open(&path).unwrap();

    conn.pragma_update(None, "user_version", 99).unwrap();
    drop(conn);

    let before = std::fs::read(&path).unwrap();
    let result = Store::open(&path);

    assert!(matches!(
        result,
        Err(StoreError::SchemaTooNew {
            found: 99,
            supported: SCHEMA_VERSION
        })
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn second_open_on_same_path_is_locked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let _first = Store::open(&path).unwrap();

    assert!(matches!(Store::open(&path), Err(StoreError::Locked)));
}

#[test]
fn backup_taken_before_migrating_existing_db() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let conn = Connection::open(&path).unwrap();

    conn.execute_batch("CREATE TABLE dummy (x INTEGER); INSERT INTO dummy VALUES (1);")
        .unwrap();
    drop(conn);

    drop(Store::open(&path).unwrap());

    assert!(dir.path().join("dune.db.bak-v0").exists());
}

#[test]
fn brand_new_database_gets_no_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");

    drop(Store::open(&path).unwrap());

    assert!(!dir.path().join("dune.db.bak-v0").exists());
}

#[tokio::test]
async fn new_database_files_are_private_to_the_owner() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let store = Store::open(&path).unwrap();

    // A write creates the WAL file.
    store
        .write(|tx| dune_store::owner::set_password_hash(tx, "hash", 1))
        .await
        .unwrap();

    for suffix in ["", "-wal", ".lock"] {
        let file = dir.path().join(format!("dune.db{suffix}"));
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();

        assert_eq!(mode & 0o077, 0, "{} has mode {mode:o}", file.display());
    }
    drop(store);
}

#[test]
fn backup_includes_committed_rows_still_in_the_wal() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let conn = Connection::open(&path).unwrap();

    conn.pragma_update(None, "journal_mode", "WAL").unwrap();
    conn.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    conn.execute_batch("CREATE TABLE dummy (x INTEGER); INSERT INTO dummy VALUES (42);")
        .unwrap();

    // `conn` stays open, so the row lives only in the -wal file.
    let store = Store::open(&path).unwrap();
    drop(store);

    let backup = Connection::open(dir.path().join("dune.db.bak-v0")).unwrap();
    let x: i64 = backup
        .query_row("SELECT x FROM dummy", [], |row| row.get(0))
        .unwrap();

    assert_eq!(x, 42);
    drop(conn);
}

#[test]
fn backup_is_private_to_the_owner() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let conn = Connection::open(&path).unwrap();

    conn.execute_batch("CREATE TABLE dummy (x INTEGER);")
        .unwrap();
    drop(conn);
    drop(Store::open(&path).unwrap());

    let mode = std::fs::metadata(dir.path().join("dune.db.bak-v0"))
        .unwrap()
        .permissions()
        .mode();

    assert_eq!(mode & 0o077, 0, "backup has mode {mode:o}");
}

#[test]
fn database_runs_in_wal_mode_with_reader_busy_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let store = Store::open(&path).unwrap();
    let reader = store.reader().unwrap();
    let mode: String = reader
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .unwrap();

    let timeout: i64 = reader
        .pragma_query_value(None, "busy_timeout", |row| row.get(0))
        .unwrap();

    assert_eq!(mode, "wal");
    assert_eq!(timeout, 5000);
}

#[test]
fn a_leftover_backup_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let conn = Connection::open(&path).unwrap();

    conn.execute_batch("CREATE TABLE dummy (x INTEGER);")
        .unwrap();
    drop(conn);
    std::fs::write(dir.path().join("dune.db.bak-v0"), b"stale").unwrap();

    drop(Store::open(&path).unwrap());

    let backup = Connection::open(dir.path().join("dune.db.bak-v0")).unwrap();

    backup.execute_batch("SELECT x FROM dummy").unwrap();
}

#[test]
fn a_non_utf8_database_path_cannot_be_backed_up_and_is_refused() {
    use std::os::unix::ffi::OsStrExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(std::ffi::OsStr::from_bytes(b"d\xffb.db"));
    let conn = Connection::open(&path).unwrap();

    conn.execute_batch("CREATE TABLE dummy (x INTEGER);")
        .unwrap();
    drop(conn);

    assert!(matches!(Store::open(&path), Err(StoreError::NonUtf8Path)));
}

#[test]
fn v1_database_migrates_to_agents_and_keeps_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let conn = Connection::open(&path).unwrap();

    conn.execute_batch(include_str!("../migrations/0001_init.sql"))
        .unwrap();
    conn.execute("INSERT INTO owner VALUES (1, 'hash', 5)", [])
        .unwrap();
    conn.execute(
        "INSERT INTO devices (id, name, token_hash, created_at) VALUES ('d1', 'laptop', 't', 7)",
        [],
    )
    .unwrap();
    conn.pragma_update(None, "user_version", 1).unwrap();
    drop(conn);

    drop(Store::open(&path).unwrap());

    assert_eq!(user_version(&path), SCHEMA_VERSION);

    let conn = Connection::open(&path).unwrap();
    let owners: i64 = conn
        .query_row("SELECT count(*) FROM owner", [], |row| row.get(0))
        .unwrap();
    let devices: i64 = conn
        .query_row("SELECT count(*) FROM devices", [], |row| row.get(0))
        .unwrap();
    let sessions: i64 = conn
        .query_row("SELECT count(*) FROM sessions", [], |row| row.get(0))
        .unwrap();

    assert_eq!((owners, devices, sessions), (1, 1, 0));

    let backup = Connection::open(dir.path().join("dune.db.bak-v1")).unwrap();
    let backed_up: i64 = backup
        .query_row("SELECT count(*) FROM devices", [], |row| row.get(0))
        .unwrap();

    assert_eq!(backed_up, 1);
}

#[test]
fn a_v3_database_migrates_to_v4_and_keeps_its_sessions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let conn = Connection::open(&path).unwrap();

    for sql in [
        include_str!("../migrations/0001_init.sql"),
        include_str!("../migrations/0002_agents.sql"),
        include_str!("../migrations/0003_session_connected_at.sql"),
    ] {
        conn.execute_batch(sql).unwrap();
    }

    conn.execute(
        "INSERT INTO engine_profiles (id, name, engine, account, created_at) VALUES ('pr', 'n', 'claude', 'a', 1)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO sessions (id, profile_id, title, state, created_at, updated_at) \
         VALUES ('s1', 'pr', 't', 'idle', 1, 1)",
        [],
    )
    .unwrap();
    conn.pragma_update(None, "user_version", 3).unwrap();
    drop(conn);

    drop(Store::open(&path).unwrap());

    assert_eq!(user_version(&path), SCHEMA_VERSION);
    assert!(dir.path().join("dune.db.bak-v3").exists());

    let conn = Connection::open(&path).unwrap();
    let (mode, cut, workdir): (String, i64, Option<String>) = conn
        .query_row(
            "SELECT mode, cut, workdir FROM sessions WHERE id = 's1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();

    assert_eq!((mode.as_str(), cut, workdir), ("project-root", 0, None));
}
