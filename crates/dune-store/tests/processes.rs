#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::open_store;
use dune_store::processes::{self, ProcessRow};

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
