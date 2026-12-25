#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::open_store;
use dune_store::usage::{self, UsageRow};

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
