#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::time::{Duration, Instant};

use dune_proto::{Command, Event, Reply};
use support::fixtures::{connected, connected_with_run, wa_thread_id};

#[tokio::test]
async fn the_first_work_item_event_is_a_real_change() {
    let (server, mut ws, run_id) = connected_with_run().await;
    let command = Command::WorkItemList {
        project_id: "club-device".into(),
    };

    let Reply::WorkItemList { items } = ws.request("w", command).await else {
        panic!("expected work_item.list");
    };

    let before = items.iter().find(|i| i.id == "wi-003").unwrap().state;
    let token = server.login("replay").await;
    // Resuming from 0 replays the script from its first event, however late
    // this client connected.
    let mut replay = server.ws(&token).await;

    replay.resume(Some(0), Some(&run_id)).await;

    loop {
        if let Event::WorkItemUpdated(item) = replay.next_envelope().await.event {
            assert_ne!(item.state, before);
            break;
        }
    }
}

#[tokio::test]
async fn script_posted_messages_are_served_by_thread_messages() {
    let (_server, mut ws) = connected().await;
    let thread_id = wa_thread_id(&mut ws).await;
    let posted = loop {
        if let Event::MessagePosted(message) = ws.next_envelope().await.event {
            break message;
        }
    };

    let command = Command::ThreadMessages {
        thread_id,
        before: None,
        limit: 200,
    };

    let Reply::ThreadMessages { messages, .. } = ws.request("m", command).await else {
        panic!("expected thread.messages");
    };

    assert_eq!(messages.last(), Some(&posted));
}

#[tokio::test]
async fn script_emits_live_machine_and_agent_updates() {
    let (_server, mut ws) = connected().await;
    let deadline = Instant::now() + Duration::from_secs(1);
    let (mut machine, mut agent) = (false, false);

    while !(machine && agent) {
        assert!(Instant::now() < deadline, "no live updates within 1 s");

        match ws.next_envelope().await.event {
            Event::MachineUpdated(_) => machine = true,
            Event::AgentUpdated(_) => agent = true,
            _ => {}
        }
    }
}

#[tokio::test]
async fn resume_with_the_same_run_replays_script_events() {
    let (server, mut ws, run_id) = connected_with_run().await;
    let token = server.login("second").await;
    let first = ws.next_envelope().await;
    let second = ws.next_envelope().await;
    let third = ws.next_envelope().await;

    assert_eq!(second.seq, first.seq + 1);

    let mut other = server.ws(&token).await;
    let welcome = other.resume(Some(second.seq), Some(&run_id)).await;

    assert_eq!(welcome.run_id, run_id);
    assert_eq!(other.next_envelope().await.seq, third.seq);
}

/// A `seq` from another daemon run means nothing here: resync instead.
#[tokio::test]
async fn resume_with_another_or_no_run_resyncs() {
    let (server, mut ws) = connected().await;
    let token = server.login("second").await;
    let seen = ws.next_envelope().await;

    for resume_run in [Some("an-earlier-run"), None] {
        let mut other = server.ws(&token).await;

        other.resume(Some(seen.seq), resume_run).await;
        let envelope = other.next_envelope().await;

        assert_eq!(envelope.seq, 0, "resume_run {resume_run:?}");
        assert!(
            matches!(envelope.event, Event::Resync { head_seq } if head_seq >= seen.seq),
            "expected resync for {resume_run:?}, got {:?}",
            envelope.event
        );
    }
}

#[tokio::test]
async fn dropping_the_serve_future_unpolled_stops_the_script() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = support::test_config(dir.path().to_owned(), true, Default::default());

    config.fixtures_tick = Duration::from_millis(10);

    let bound = dune_daemon::server::start(config, std::future::pending())
        .await
        .unwrap();

    drop(bound.serve);
    tokio::time::sleep(Duration::from_millis(50)).await;

    let head = bound.hub.head_seq();

    tokio::time::sleep(Duration::from_millis(200)).await;

    assert_eq!(bound.hub.head_seq(), head, "the script kept publishing");
}
