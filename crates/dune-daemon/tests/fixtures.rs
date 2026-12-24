#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::HashSet;
use std::time::{Duration, Instant};

use dune_proto::model::channel::MessagePart;
use dune_proto::{Command, Event, Reply};
use support::{WsClient, start};

async fn connected() -> (support::TestServer, WsClient) {
    let (server, ws, _) = connected_with_run().await;

    (server, ws)
}

/// Like `connected`, also returning the `run_id` from the welcome.
async fn connected_with_run() -> (support::TestServer, WsClient, String) {
    let server = start(true).await;
    let token = server.login("fixtures").await;
    let mut ws = server.ws(&token).await;
    let run_id = ws.hello(None).await.run_id;

    (server, ws, run_id)
}

fn list_threads(project: &str) -> Command {
    Command::ThreadList {
        project_id: project.to_owned(),
    }
}

async fn wa_thread_id(ws: &mut WsClient) -> String {
    let Reply::ThreadList { threads } = ws.request("t", list_threads("club-device")).await else {
        panic!("expected thread.list");
    };

    threads
        .into_iter()
        .find(|t| t.title == "WA login flow")
        .expect("WA login flow thread")
        .id
}

#[tokio::test]
async fn welcome_flags_fixtures_mode() {
    let server = start(true).await;
    let token = server.login("fixtures").await;
    let mut ws = server.ws(&token).await;

    assert!(ws.hello(None).await.fixtures);
}

#[tokio::test]
async fn project_list_returns_the_three_v9_projects() {
    let (_server, mut ws) = connected().await;
    let Reply::ProjectList { projects } = ws.request("p", Command::ProjectList).await else {
        panic!("expected project.list");
    };
    let names: Vec<&str> = projects.iter().map(|p| p.name.as_str()).collect();

    assert_eq!(names, ["club-device", "dune", "infra"]);
    assert_eq!(projects[0].pending_for_owner, 1);
    assert_eq!(projects[1].agents_working, 1);
}

#[tokio::test]
async fn team_list_groups_agents_by_team_with_leads() {
    let (_server, mut ws) = connected().await;
    let command = Command::TeamList {
        project_id: "club-device".into(),
    };
    let Reply::TeamList { teams, agents } = ws.request("t", command).await else {
        panic!("expected team.list");
    };
    let development = teams.iter().find(|t| t.name == "Development").unwrap();

    assert_eq!(development.lead, "Mark");
    assert!(development.members.iter().any(|m| m == "Leo"));
    assert_eq!(teams.len(), 6);

    let tony = agents.iter().find(|a| a.name == "Tony").unwrap();

    assert_eq!(tony.machine.as_deref(), Some("devbox"));
    for team in &teams {
        for member in &team.members {
            assert!(
                agents
                    .iter()
                    .any(|a| &a.name == member && a.team_id == team.id)
            );
        }
    }
}

#[tokio::test]
async fn thread_messages_include_mentions_and_an_approval_part() {
    let (_server, mut ws) = connected().await;
    let thread_id = wa_thread_id(&mut ws).await;
    let command = Command::ThreadMessages {
        thread_id,
        before: None,
        limit: 50,
    };
    let Reply::ThreadMessages { messages, has_more } = ws.request("m", command).await else {
        panic!("expected thread.messages");
    };
    let parts: Vec<&MessagePart> = messages.iter().flat_map(|m| &m.parts).collect();

    assert!(!has_more);
    assert_eq!(messages[0].author, "Pearl");
    assert!(
        parts
            .iter()
            .any(|p| matches!(p, MessagePart::Mention { .. }))
    );
    assert!(
        parts
            .iter()
            .any(|p| matches!(p, MessagePart::Approval { .. }))
    );
}

#[tokio::test]
async fn thread_messages_page_backwards_with_before_and_limit() {
    let (_server, mut ws) = connected().await;
    let thread_id = wa_thread_id(&mut ws).await;
    let page = |before: Option<String>, limit| Command::ThreadMessages {
        thread_id: thread_id.clone(),
        before,
        limit,
    };
    let Reply::ThreadMessages { messages: all, .. } = ws.request("a", page(None, 100)).await else {
        panic!("expected thread.messages");
    };
    let Reply::ThreadMessages { messages, has_more } = ws.request("b", page(None, 3)).await else {
        panic!("expected thread.messages");
    };

    assert!(has_more);
    assert_eq!(messages, all[all.len() - 3..]);

    let before = messages[0].id.clone();
    let Reply::ThreadMessages {
        messages: older,
        has_more,
    } = ws.request("c", page(Some(before), 2)).await
    else {
        panic!("expected thread.messages");
    };

    assert_eq!(older, all[all.len() - 5..all.len() - 3]);
    assert!(has_more);
}

#[tokio::test]
async fn inbox_items_point_to_a_thread_and_message() {
    let (_server, mut ws) = connected().await;
    let Reply::InboxList { items } = ws.request("i", Command::InboxList).await else {
        panic!("expected inbox.list");
    };
    let mut thread_ids = HashSet::new();

    for project in ["club-device", "dune", "infra"] {
        let Reply::ThreadList { threads } = ws.request("t", list_threads(project)).await else {
            panic!("expected thread.list");
        };

        thread_ids.extend(threads.into_iter().map(|t| t.id));
    }

    assert_eq!(items.len(), 3);
    for item in &items {
        assert!(thread_ids.contains(&item.thread_id), "{}", item.thread_id);

        let command = Command::ThreadMessages {
            thread_id: item.thread_id.clone(),
            before: None,
            limit: 100,
        };
        let Reply::ThreadMessages { messages, .. } = ws.request("m", command).await else {
            panic!("expected thread.messages");
        };

        assert!(messages.iter().any(|m| m.id == item.message_id));
    }
}

#[tokio::test]
async fn machine_and_work_item_lists_match_the_scenario() {
    let (_server, mut ws) = connected().await;
    let Reply::MachineList { machines } = ws.request("m", Command::MachineList).await else {
        panic!("expected machine.list");
    };
    let names: Vec<&str> = machines.iter().map(|m| m.name.as_str()).collect();

    assert_eq!(names, ["build-box", "devbox", "mac", "prod"]);
    assert_eq!(machines[0].used_by, ["Mark", "Leo"]);

    let command = Command::WorkItemList {
        project_id: "club-device".into(),
    };
    let Reply::WorkItemList { items } = ws.request("w", command).await else {
        panic!("expected work_item.list");
    };
    let states: HashSet<_> = items.iter().map(|i| format!("{:?}", i.state)).collect();

    assert_eq!(states.len(), 6);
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
