#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_store::Store;
use rusqlite::Connection;

fn user_version(path: &std::path::Path) -> u32 {
    let conn = Connection::open(path).unwrap();

    conn.pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap()
}

#[test]
fn a_v4_database_migrates_to_v5() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("dune.db");
    let conn = Connection::open(&path).unwrap();

    for sql in [
        include_str!("../migrations/0001_init.sql"),
        include_str!("../migrations/0002_agents.sql"),
        include_str!("../migrations/0003_session_connected_at.sql"),
        include_str!("../migrations/0004_agent_services.sql"),
    ] {
        conn.execute_batch(sql).unwrap();
    }

    conn.execute(
        "INSERT INTO projects (id, name, path, created_at) VALUES ('p1', 'a', '/a', 1)",
        [],
    )
    .unwrap();
    conn.pragma_update(None, "user_version", 4).unwrap();
    drop(conn);

    drop(Store::open(&path).unwrap());

    assert_eq!(user_version(&path), 5);
    assert!(dir.path().join("dune.db.bak-v4").exists());

    let conn = Connection::open(&path).unwrap();
    let runs: i64 = conn
        .query_row("SELECT count(*) FROM init_runs", [], |row| row.get(0))
        .unwrap();
    let projects: i64 = conn
        .query_row("SELECT count(*) FROM projects", [], |row| row.get(0))
        .unwrap();

    assert_eq!((runs, projects), (0, 1));
}
