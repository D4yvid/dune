//! The worktree and delete requests and replies of the launcher wire format.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use dune_launcher::protocol::{MergeOutcome, Reply, Request, decode_request};
use serde_json::{Value, json};

const SESSION: &str = "s_0123456789abcdef";

#[test]
fn the_worktree_requests_decode() {
    assert_eq!(
        decode_request(&format!(
            r#"{{"v":1,"op":"create_worktree","project":"demo","session":"{SESSION}","base":"main"}}"#
        ))
        .unwrap(),
        Request::CreateWorktree {
            project: "demo".to_owned(),
            session: SESSION.to_owned(),
            base: "main".to_owned(),
        }
    );
    assert_eq!(
        decode_request(&format!(
            r#"{{"v":1,"op":"merge_worktree","project":"demo","session":"{SESSION}","base":"main"}}"#
        ))
        .unwrap(),
        Request::MergeWorktree {
            project: "demo".to_owned(),
            session: SESSION.to_owned(),
            base: "main".to_owned(),
            into: None,
        }
    );
    assert_eq!(
        decode_request(&format!(
            r#"{{"v":1,"op":"delete_session","session":"{SESSION}"}}"#
        ))
        .unwrap(),
        Request::DeleteSession {
            session: SESSION.to_owned(),
            project: None,
            worktree_base: None,
        }
    );
}

#[test]
fn worktree_defaults_to_false_in_a_spawn() {
    let line = format!(
        r#"{{"v":1,"op":"spawn_holder","session":"{SESSION}","engine_argv":["dune"],"engine_kind":"acp"}}"#
    );
    let Request::SpawnHolder(spawn) = decode_request(&line).unwrap() else {
        panic!("not a spawn");
    };

    assert!(!spawn.worktree);

    let line = line.replace(r#""acp""#, r#""acp","worktree":true"#);
    let Request::SpawnHolder(spawn) = decode_request(&line).unwrap() else {
        panic!("not a spawn");
    };

    assert!(spawn.worktree);
}

fn outcome() -> MergeOutcome {
    MergeOutcome {
        commit: Some("0123abcd".to_owned()),
        conflicts: vec!["src/a.rs".to_owned()],
        uncommitted: 2,
        packages_changed: true,
        warnings: Vec::new(),
    }
}

#[test]
fn the_worktree_replies_have_the_exact_wire_shapes() {
    let line = |reply: Reply| serde_json::from_str::<Value>(&reply.to_line()).unwrap();

    assert_eq!(
        line(Reply::Worktree {
            workdir: PathBuf::from("/work/.dune-worktrees/demo/s_1"),
            branch: "dune/s_1".to_owned(),
            warnings: Vec::new(),
        }),
        json!({"ok": true, "workdir": "/work/.dune-worktrees/demo/s_1", "branch": "dune/s_1"})
    );
    assert_eq!(
        line(Reply::Merged(outcome())),
        json!({"ok": true, "merge": {
            "commit": "0123abcd",
            "conflicts": ["src/a.rs"],
            "uncommitted": 2,
            "packages_changed": true,
        }})
    );
    assert_eq!(
        line(Reply::Merged(MergeOutcome {
            warnings: vec!["w".to_owned()],
            ..outcome()
        }))["merge"]["warnings"],
        json!(["w"])
    );
    assert_eq!(
        line(Reply::Worktree {
            workdir: PathBuf::from("/w"),
            branch: "b".to_owned(),
            warnings: vec!["w".to_owned()],
        })["warnings"],
        json!(["w"])
    );
    assert_eq!(
        line(Reply::Deleted { kept_branch: true }),
        json!({"ok": true, "deleted": true, "kept_branch": true})
    );
}

#[test]
fn the_worktree_requests_and_replies_round_trip() {
    for request in [
        Request::CreateWorktree {
            project: "demo".to_owned(),
            session: SESSION.to_owned(),
            base: "feature/x".to_owned(),
        },
        Request::MergeWorktree {
            project: "demo".to_owned(),
            session: SESSION.to_owned(),
            base: "main".to_owned(),
            into: Some("s_00000000000000aa".to_owned()),
        },
        Request::DeleteSession {
            session: SESSION.to_owned(),
            project: Some("demo".to_owned()),
            worktree_base: Some("main".to_owned()),
        },
    ] {
        assert_eq!(decode_request(&request.to_line()).unwrap(), request);
    }

    let empty = MergeOutcome {
        commit: None,
        conflicts: Vec::new(),
        uncommitted: 0,
        packages_changed: false,
        warnings: vec!["lfs".to_owned()],
    };

    for reply in [
        Reply::Worktree {
            workdir: PathBuf::from("/work/.dune-worktrees/demo/s_1"),
            branch: "dune/s_1".to_owned(),
            warnings: vec!["lfs".to_owned()],
        },
        Reply::Merged(outcome()),
        Reply::Merged(empty),
        Reply::Deleted { kept_branch: false },
    ] {
        assert_eq!(Reply::decode(&reply.to_line()).unwrap(), reply);
    }

    // Unknown fields in a merge outcome are ignored.
    let line = r#"{"ok":true,"merge":{"commit":null,"conflicts":[],"uncommitted":0,"packages_changed":false,"new":1}}"#;

    assert!(matches!(Reply::decode(line).unwrap(), Reply::Merged(_)));
}
