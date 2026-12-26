use dune_proto::model::transcript::PermissionOption;
use serde_json::json;

use super::*;
use crate::agents::revive::{candidate, prompted_since};

fn row(state: &str, socket: Option<&str>) -> SessionRow {
    SessionRow {
        id: "s_1".to_owned(),
        project_id: None,
        profile_id: "e_1".to_owned(),
        title: "t".to_owned(),
        state: state.to_owned(),
        error: None,
        acp_session_id: Some("acp".to_owned()),
        resume_token: None,
        holder_socket: socket.map(str::to_owned),
        last_applied_seq: 0,
        created_at: 1,
        updated_at: 1,
        mode: "project-root".into(),
        workdir: None,
        branch: None,
        base_branch: None,
        mcp_token_hash: None,
        cut: false,
    }
}

fn permission(request_id: &str, answer: Option<&str>, expired: bool) -> SessionItem {
    SessionItem::Permission {
        request_id: request_id.to_owned(),
        title: "Run ls".to_owned(),
        options: vec![PermissionOption {
            id: "allow".to_owned(),
            name: "Allow".to_owned(),
            kind: "allow_once".to_owned(),
        }],
        answer: answer.map(str::to_owned),
        expired,
    }
}

fn user(pending: bool) -> SessionItem {
    SessionItem::User {
        text: "x".to_owned(),
        at: 1,
        pending,
        dropped: false,
    }
}

fn turn_end() -> SessionItem {
    SessionItem::TurnEnd {
        stop_reason: "end_turn".to_owned(),
        secs: 1,
    }
}

#[test]
fn only_live_states_with_a_socket_are_candidates() {
    assert_eq!(candidate(&row("working", Some("/s"))), Some("/s"));
    assert_eq!(candidate(&row("idle", Some("/s"))), Some("/s"));
    assert_eq!(candidate(&row("waiting_owner", Some("/s"))), Some("/s"));
    assert_eq!(candidate(&row("sleeping", Some("/s"))), Some("/s"));
    assert_eq!(candidate(&row("error", Some("/s"))), None);
    assert_eq!(candidate(&row("closed", Some("/s"))), None);
    assert_eq!(candidate(&row("idle", None)), None);

    let mut unopened = row("idle", Some("/s"));

    unopened.acp_session_id = None;

    assert_eq!(candidate(&unopened), None);
}

#[test]
fn only_unanswered_live_permissions_are_answerable_again() {
    let items = [
        permission("1", None, true),
        permission("2", Some("allow"), false),
        permission("\"three\"", None, false),
    ];
    let open = open_permissions(&items);

    assert_eq!(open.len(), 1);
    assert_eq!(open["\"three\""], json!("three"));
}

#[test]
fn a_turn_is_open_until_its_turn_end_past_queued_prompts() {
    let working = row("working", Some("/s"));

    assert!(turn_open(&working, &[user(false)]));
    assert!(turn_open(&working, &[user(false), user(true)]));
    assert!(!turn_open(&working, &[user(false), turn_end(), user(true)]));
    assert!(!turn_open(&working, &[]));
    assert!(!turn_open(&row("idle", Some("/s")), &[user(false)]));
}

#[test]
fn only_a_prompt_since_the_connection_counts() {
    let at = |at: u64, pending: bool| SessionItem::User {
        text: "x".to_owned(),
        at,
        pending,
        dropped: false,
    };

    assert!(!prompted_since(&[], 10));
    assert!(!prompted_since(&[at(9, false), at(12, true)], 10));
    assert!(prompted_since(&[at(9, false), at(10, false)], 10));
}
