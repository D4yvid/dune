#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_store::Store;
use dune_store::processes::{self, ProcessRow};
use dune_store::usage::{self, UsageRow};

fn open_store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();

    (dir, store)
}

fn process(pid: u32, start_time: u64, started_at: u64) -> ProcessRow {
    ProcessRow {
        pid,
        start_time,
        role: "agent".into(),
        unix_user: "dune-agent".into(),
        parent_pid: Some(1),
        session_id: Some("gone".into()),
        project_id: None,
        command: "claude".into(),
        started_at,
        exited_at: None,
        exit_status: None,
    }
}

#[tokio::test]
async fn a_process_is_recorded_once_per_pid_and_start_time() {
    let (_dir, store) = open_store();
    let first = store
        .write(|tx| processes::record_process(tx, &process(10, 5, 1)))
        .await
        .unwrap();
    let again = store
        .write(|tx| processes::record_process(tx, &process(10, 5, 2)))
        .await
        .unwrap();
    let reused = store
        .write(|tx| processes::record_process(tx, &process(10, 6, 3)))
        .await
        .unwrap();

    assert_eq!((first, again, reused), (true, false, true));
    assert_eq!(
        processes::list_live(&store.reader().unwrap())
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn mark_exited_moves_it_out_of_the_live_list() {
    let (_dir, store) = open_store();

    store
        .write(|tx| processes::record_process(tx, &process(10, 5, 1)).map(|_| ()))
        .await
        .unwrap();
    store
        .write(|tx| processes::mark_exited(tx, 10, 5, 99, Some(3)))
        .await
        .unwrap();

    let reader = store.reader().unwrap();
    let history = processes::list_history(&reader, 10).unwrap();

    assert!(processes::list_live(&reader).unwrap().is_empty());
    assert_eq!(history[0].exited_at, Some(99));
    assert_eq!(history[0].exit_status, Some(3));
    assert_eq!(history[0].session_id.as_deref(), Some("gone"));
}

#[tokio::test]
async fn history_is_newest_first_and_limited() {
    let (_dir, store) = open_store();

    store
        .write(|tx| {
            for (pid, at) in [(1, 10), (2, 30), (3, 20)] {
                processes::record_process(tx, &process(pid, 1, at))?;
            }

            Ok(())
        })
        .await
        .unwrap();

    let pids: Vec<u32> = processes::list_history(&store.reader().unwrap(), 2)
        .unwrap()
        .iter()
        .map(|row| row.pid)
        .collect();

    assert_eq!(pids, vec![2, 3]);
}

fn usage_row(scope: &str, minute: u64, cpu: f64) -> UsageRow {
    UsageRow {
        scope: scope.into(),
        minute,
        cpu_avg: cpu,
        rss_avg: 100,
        rss_max: 200,
        read_bytes: Some(1),
        write_bytes: None,
    }
}

#[tokio::test]
async fn usage_rows_replace_by_scope_and_minute() {
    let (_dir, store) = open_store();

    store
        .write(|tx| usage::put_usage(tx, &usage_row("host", 1, 0.5)))
        .await
        .unwrap();
    store
        .write(|tx| usage::put_usage(tx, &usage_row("host", 1, 0.75)))
        .await
        .unwrap();

    let rows = usage::usage_range(&store.reader().unwrap(), "host", 0, 10).unwrap();

    assert_eq!(rows, vec![usage_row("host", 1, 0.75)]);
}

#[tokio::test]
async fn usage_range_is_inclusive_and_ordered() {
    let (_dir, store) = open_store();

    store
        .write(|tx| {
            for minute in [5, 3, 4, 6, 2] {
                usage::put_usage(tx, &usage_row("s1", minute, 0.1))?;
            }

            usage::put_usage(tx, &usage_row("s2", 4, 0.1))
        })
        .await
        .unwrap();

    let minutes: Vec<u64> = usage::usage_range(&store.reader().unwrap(), "s1", 3, 5)
        .unwrap()
        .iter()
        .map(|row| row.minute)
        .collect();

    assert_eq!(minutes, vec![3, 4, 5]);
}

#[tokio::test]
async fn prune_removes_rows_before_the_cutoff() {
    let (_dir, store) = open_store();

    store
        .write(|tx| {
            for minute in [1, 2, 3] {
                usage::put_usage(tx, &usage_row("h", minute, 0.1))?;
            }

            Ok(())
        })
        .await
        .unwrap();

    let removed = store.write(|tx| usage::prune_usage(tx, 3)).await.unwrap();
    let left = usage::usage_range(&store.reader().unwrap(), "h", 0, 10).unwrap();

    assert_eq!(removed, 2);
    assert_eq!(left.len(), 1);
}
