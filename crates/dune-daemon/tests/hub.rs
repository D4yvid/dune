use dune_daemon::hub::{Backlog, Hub};
use dune_proto::Event;

fn event(n: u64) -> Event {
    Event::MessageSeen {
        message_id: n.to_string(),
        agent: "a".into(),
    }
}

fn hub_with(capacity: usize, count: u64) -> Hub {
    let hub = Hub::new(capacity);
    for n in 0..count {
        hub.publish(event(n));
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
    let hub = Hub::new(8);
    let got: Vec<u64> = (0..3).map(|n| hub.publish(event(n)).seq).collect();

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
    let hub = Hub::new(8);
    let mut sub = hub.subscribe(None);
    let published = hub.publish(event(1));

    let received = sub.live.recv().await.unwrap();

    assert_eq!(received.seq, published.seq);
}
