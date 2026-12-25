#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::collections::HashSet;
use std::time::Duration;

use dune_proto::model::channel::MessagePart;
use dune_proto::model::team::AgentStatus;
use dune_proto::{Command, Reply};
use support::fixtures::{connected, connected_with_tick, list_threads, wa_thread_id};
use support::start;

/// A script tick no test lives long enough to see.
const QUIET: Duration = Duration::from_secs(86_400);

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
}

#[tokio::test]
async fn project_counters_are_derived_from_agents_and_the_inbox() {
    let (_server, mut ws) = connected().await;
    let Reply::ProjectList { projects } = ws.request("p", Command::ProjectList).await else {
        panic!("expected project.list");
    };

    let Reply::InboxList { items } = ws.request("i", Command::InboxList).await else {
        panic!("expected inbox.list");
    };

    for project in &projects {
        let pending = items.iter().filter(|i| i.project_id == project.id).count();
        let command = Command::TeamList {
            project_id: project.id.clone(),
        };

        let Reply::TeamList { agents, .. } = ws.request("t", command).await else {
            panic!("expected team.list");
        };

        let working = agents
            .iter()
            .filter(|a| a.status == AgentStatus::Working)
            .count();

        assert_eq!(
            project.pending_for_owner,
            u32::try_from(pending).unwrap(),
            "{}",
            project.id
        );
        assert_eq!(
            project.agents_working,
            u32::try_from(working).unwrap(),
            "{}",
            project.id
        );
    }

    assert_eq!(projects[0].agents_working, 3);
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
    // The live script appends to this thread; keep it quiet so the three
    // pages are cut from the same snapshot.
    let (_server, mut ws) = connected_with_tick(QUIET).await;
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
