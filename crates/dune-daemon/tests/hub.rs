#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::time::Duration;

use dune_daemon::hub::{Backlog, Hub};
use dune_proto::Event;
use tokio::sync::Barrier;

const RUN: &str = "run-a";

fn event(n: u64) -> Event {
    Event::MessageSeen {
        message_id: n.to_string(),
        agent: "a".into(),
    }
}

fn hub_with(capacity: usize, count: u64) -> Hub {
    let hub = Hub::new(capacity, RUN.into());
    for n in 0..count {
        hub.publish(event(n)).unwrap();
    }
    hub
}

fn seqs(backlog: Backlog) -> Vec<u64> {
    match backlog {
        Backlog::Replay(items) => items.into_iter().map(|e| e.seq).collect(),
        Backlog::Resync { .. } => panic!("expected replay"),
    }
}

#[test]
fn seq_starts_at_one_and_increments() {
    let hub = Hub::new(8, RUN.into());
    let got: Vec<u64> = (0..3).map(|n| hub.publish(event(n)).unwrap()).collect();

    assert_eq!(got, vec![1, 2, 3]);
    assert_eq!(hub.head_seq(), 3);
}

#[test]
fn resume_replays_missed_events() {
    let hub = hub_with(8, 5);

    assert_eq!(seqs(hub.subscribe(Some(2)).backlog), vec![3, 4, 5]);
}

#[test]
fn resume_at_head_replays_nothing() {
    let hub = hub_with(8, 5);

    assert_eq!(hub.subscribe(Some(5)).backlog, Backlog::Replay(vec![]));
}

#[test]
fn no_resume_replays_nothing() {
    let hub = hub_with(8, 5);

    assert_eq!(hub.subscribe(None).backlog, Backlog::Replay(vec![]));
}

#[test]
fn resume_older_than_ring_resyncs() {
    let hub = hub_with(4, 10);

    assert_eq!(
        hub.subscribe(Some(2)).backlog,
        Backlog::Resync { head_seq: 10 }
    );
}

#[test]
fn resume_at_ring_edge_replays() {
    let hub = hub_with(4, 10);

    assert_eq!(seqs(hub.subscribe(Some(6)).backlog), vec![7, 8, 9, 10]);
}

#[test]
fn resume_ahead_of_head_resyncs() {
    let hub = hub_with(8, 3);

    assert_eq!(
        hub.subscribe(Some(50)).backlog,
        Backlog::Resync { head_seq: 3 }
    );
}

#[tokio::test]
async fn live_receives_after_subscribe() {
    let hub = Hub::new(8, RUN.into());
    let mut sub = hub.subscribe(None);
    let published = hub.publish(event(1)).unwrap();

    let received = sub.live.recv().await.unwrap();

    assert_eq!(received.seq, published);
}

#[test]
fn resume_from_the_same_run_replays() {
    let hub = hub_with(8, 5);

    assert_eq!(hub.run_id(), RUN);
    assert_eq!(seqs(hub.resume(Some(2), Some(RUN)).backlog), vec![3, 4, 5]);
}

#[test]
fn resume_from_another_or_no_run_resyncs() {
    let hub = hub_with(8, 5);

    for run in [Some("run-b"), None] {
        assert_eq!(
            hub.resume(Some(2), run).backlog,
            Backlog::Resync { head_seq: 5 },
            "run {run:?}"
        );
    }
}

#[test]
fn no_resume_point_ignores_the_run() {
    let hub = hub_with(8, 5);

    assert_eq!(
        hub.resume(None, Some("run-b")).backlog,
        Backlog::Replay(vec![])
    );
}

#[test]
fn resume_two_before_the_oldest_resyncs_and_one_before_replays() {
    // Capacity 4 after 10 events keeps seq 7..=10, so the oldest is 7.
    let hub = hub_with(4, 10);

    assert_eq!(
        hub.subscribe(Some(5)).backlog,
        Backlog::Resync { head_seq: 10 }
    );
    assert_eq!(seqs(hub.subscribe(Some(6)).backlog), vec![7, 8, 9, 10]);
}

#[test]
fn resume_just_past_the_head_resyncs() {
    let hub = hub_with(8, 3);

    assert_eq!(
        hub.subscribe(Some(4)).backlog,
        Backlog::Resync { head_seq: 3 }
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn backlog_plus_live_covers_every_seq_exactly_once_under_concurrent_publishing() {
    const PUBLISHERS: u64 = 4;
    const BEFORE: u64 = 100;
    // The second part: half races with the subscribe, half comes after it.
    const RACING: u64 = 75;
    const AFTER: u64 = 75;
    // One extra event published by the subscriber itself.
    const TOTAL: u64 = PUBLISHERS * (BEFORE + RACING + AFTER) + 1;
    const OWN: &str = "9999";

    let hub = Hub::new(2048, RUN.into());
    let parties = usize::try_from(PUBLISHERS).unwrap() + 1;
    let (first_part_done, subscribed) = (
        Arc::new(Barrier::new(parties)),
        Arc::new(Barrier::new(parties)),
    );

    let publishers: Vec<_> = (0..PUBLISHERS)
        .map(|p| {
            let (hub, first_part_done, subscribed) =
                (hub.clone(), first_part_done.clone(), subscribed.clone());

            tokio::spawn(async move {
                let mut n = p * 1000;

                for _ in 0..BEFORE {
                    hub.publish(event(n)).unwrap();
                    n += 1;
                }

                first_part_done.wait().await;

                // These race with the subscribe below.
                for _ in 0..RACING {
                    hub.publish(event(n)).unwrap();
                    n += 1;
                    tokio::task::yield_now().await;
                }

                // These are published only after the subscribe, so live
                // carries publisher events for sure.
                subscribed.wait().await;

                for _ in 0..AFTER {
                    hub.publish(event(n)).unwrap();
                    n += 1;
                    tokio::task::yield_now().await;
                }
            })
        })
        .collect();

    first_part_done.wait().await;

    // Subscribe while the publishers are in the middle of their racing part.
    while hub.head_seq() < PUBLISHERS * BEFORE + PUBLISHERS {
        tokio::task::yield_now().await;
    }

    let mut sub = hub.subscribe(Some(0));
    let mut seen = seqs(sub.backlog);

    subscribed.wait().await;
    hub.publish(event(OWN.parse().unwrap())).unwrap();

    assert!(seen.len() >= usize::try_from(PUBLISHERS * BEFORE).unwrap());

    let mut last = seen.last().copied().unwrap_or(0);
    let mut from_publishers = 0;

    let collect = async {
        while last < TOTAL {
            let envelope = sub.live.recv().await.unwrap();

            // Live envelopes at or below the last replayed one are duplicates.
            if envelope.seq > last {
                last = envelope.seq;
                seen.push(envelope.seq);

                if !matches!(&envelope.event, Event::MessageSeen { message_id, .. } if message_id == OWN)
                {
                    from_publishers += 1;
                }
            }
        }
    };

    tokio::time::timeout(Duration::from_secs(10), collect)
        .await
        .expect("live stream stalled");

    for publisher in publishers {
        publisher.await.unwrap();
    }

    assert!(
        from_publishers >= PUBLISHERS * AFTER,
        "only {from_publishers} live events came from the publishers"
    );
    assert_eq!(seen, (1..=TOTAL).collect::<Vec<_>>());
}
