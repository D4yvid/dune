//! The launcher wire format: one JSON request line in, one reply line out.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use dune_launcher::protocol::{EngineKind, ErrorCode, Reply, Request, SpawnHolder, decode_request};
use serde_json::{Value, json};

fn refusal(line: &str) -> (ErrorCode, String) {
    match decode_request(line) {
        Err(Reply::Error { error, message }) => (error, message),
        other => panic!("{line} decoded to {other:?}"),
    }
}

#[test]
fn every_op_decodes() {
    let spawn = decode_request(
        r#"{"v":1,"op":"spawn_holder","session":"s_0123456789abcdef","engine_argv":["dune","acp","fake"],"engine_kind":"acp","project":"demo","account":"main","env":{"DUNE_HOLD_IDLE_TTL":"5"}}"#,
    )
    .unwrap();

    assert_eq!(
        spawn,
        Request::SpawnHolder(SpawnHolder {
            session: "s_0123456789abcdef".to_owned(),
            engine_argv: vec!["dune".to_owned(), "acp".to_owned(), "fake".to_owned()],
            engine_kind: EngineKind::Acp,
            project: Some("demo".to_owned()),
            account: Some("main".to_owned()),
            env: BTreeMap::from([("DUNE_HOLD_IDLE_TTL".to_owned(), "5".to_owned())]),
            worktree: false,
        })
    );
    assert_eq!(
        decode_request(r#"{"v":1,"op":"create_project","name":"a"}"#).unwrap(),
        Request::CreateProject {
            name: "a".to_owned()
        }
    );
    assert_eq!(
        decode_request(r#"{"v":1,"op":"clone_project","name":"a","url":"https://x/y"}"#).unwrap(),
        Request::CloneProject {
            name: "a".to_owned(),
            url: "https://x/y".to_owned()
        }
    );
    assert_eq!(
        decode_request(r#"{"v":1,"op":"kill_holder","session":"s_0123456789abcdef"}"#).unwrap(),
        Request::KillHolder {
            session: "s_0123456789abcdef".to_owned(),
            remove: false,
        }
    );
    assert_eq!(
        decode_request(
            r#"{"v":1,"op":"kill_holder","session":"s_0123456789abcdef","remove":true}"#
        )
        .unwrap(),
        Request::KillHolder {
            session: "s_0123456789abcdef".to_owned(),
            remove: true,
        }
    );
    assert_eq!(
        decode_request(r#"{"v":1,"op":"import_project","path":"/work/a"}"#).unwrap(),
        Request::ImportProject {
            path: PathBuf::from("/work/a")
        }
    );
}

#[test]
fn optional_spawn_fields_default_to_none_and_empty() {
    let request = decode_request(
        r#"{"v":1,"op":"spawn_holder","session":"s_0123456789abcdef","engine_argv":["dune"],"engine_kind":"claude"}"#,
    )
    .unwrap();

    let Request::SpawnHolder(spawn) = request else {
        panic!("not a spawn");
    };

    assert_eq!(spawn.project, None);
    assert_eq!(spawn.account, None);
    assert!(spawn.env.is_empty());
}

#[test]
fn unknown_fields_are_ignored() {
    let request =
        decode_request(r#"{"v":1,"op":"create_project","name":"a","color":"red","extra":{}}"#)
            .unwrap();

    assert_eq!(
        request,
        Request::CreateProject {
            name: "a".to_owned()
        }
    );
}

#[test]
fn v2_is_refused() {
    let (code, message) = refusal(r#"{"v":2,"op":"create_project","name":"a"}"#);

    assert_eq!(code, ErrorCode::BadRequest);
    assert_eq!(message, "launcher protocol 1 cannot serve v2");
}

#[test]
fn a_request_without_v_or_with_v0_is_refused() {
    assert_eq!(
        refusal(r#"{"op":"create_project","name":"a"}"#).0,
        ErrorCode::BadRequest
    );
    assert_eq!(
        refusal(r#"{"v":0,"op":"create_project","name":"a"}"#).0,
        ErrorCode::BadRequest
    );
}

#[test]
fn an_unknown_op_and_garbage_are_bad_requests() {
    let (code, message) = refusal(r#"{"v":1,"op":"format_disk"}"#);

    assert_eq!(code, ErrorCode::BadRequest);
    assert!(message.contains("format_disk"), "{message}");
    assert_eq!(refusal("not json").0, ErrorCode::BadRequest);
    assert_eq!(
        refusal(r#"{"v":1,"op":"create_project"}"#).0,
        ErrorCode::BadRequest
    );
}

#[test]
fn replies_have_the_exact_wire_shapes() {
    let line = |reply: Reply| serde_json::from_str::<Value>(&reply.to_line()).unwrap();

    assert_eq!(
        line(Reply::Holder {
            socket: PathBuf::from("/s/hold.sock"),
            pid: 42
        }),
        json!({"ok": true, "socket": "/s/hold.sock", "pid": 42})
    );
    assert_eq!(
        line(Reply::Project {
            path: PathBuf::from("/work/a")
        }),
        json!({"ok": true, "path": "/work/a"})
    );
    assert_eq!(
        line(Reply::Killed { found: true }),
        json!({"ok": true, "killed": true})
    );
    assert_eq!(
        line(Reply::error(ErrorCode::Forbidden, "no")),
        json!({"ok": false, "error": "forbidden", "message": "no"})
    );

    for (code, name) in [
        (ErrorCode::BadRequest, "bad_request"),
        (ErrorCode::Conflict, "conflict"),
        (ErrorCode::Failed, "failed"),
    ] {
        assert_eq!(line(Reply::error(code, "m"))["error"], name);
    }
}

#[test]
fn requests_and_replies_round_trip() {
    let request = Request::CloneProject {
        name: "a".to_owned(),
        url: "https://x/y".to_owned(),
    };

    let encoded = request.to_line();

    assert_eq!(serde_json::from_str::<Value>(&encoded).unwrap()["v"], 1);
    assert_eq!(decode_request(&encoded).unwrap(), request);

    for reply in [
        Reply::Holder {
            socket: PathBuf::from("/s/hold.sock"),
            pid: 7,
        },
        Reply::Project {
            path: PathBuf::from("/work/a"),
        },
        Reply::Killed { found: false },
        Reply::error(ErrorCode::Conflict, "exists"),
    ] {
        assert_eq!(Reply::decode(&reply.to_line()).unwrap(), reply);
    }

    assert!(Reply::decode(r#"{"ok":true}"#).is_err());
    assert!(Reply::decode("nope").is_err());
}

#[test]
fn an_unknown_engine_kind_is_refused() {
    let spawn = |kind: &str| {
        format!(
            r#"{{"v":1,"op":"spawn_holder","session":"s_0123456789abcdef","engine_argv":["dune"]{kind}}}"#
        )
    };

    for kind in [
        r#","engine_kind":"gemini""#,
        r#","engine_kind":"""#,
        r#","engine_kind":1"#,
        "",
    ] {
        assert_eq!(refusal(&spawn(kind)).0, ErrorCode::BadRequest, "{kind}");
    }

    for (kind, expected) in [
        ("claude", EngineKind::Claude),
        ("codex", EngineKind::Codex),
        ("acp", EngineKind::Acp),
    ] {
        let line = spawn(&format!(r#","engine_kind":"{kind}""#));
        let Request::SpawnHolder(request) = decode_request(&line).unwrap() else {
            panic!("not a spawn");
        };

        assert_eq!(request.engine_kind, expected);
    }
}

#[test]
fn the_engine_kind_names_the_account_variable() {
    assert_eq!(EngineKind::Claude.account_var(), Some("CLAUDE_CONFIG_DIR"));
    assert_eq!(EngineKind::Codex.account_var(), Some("CODEX_HOME"));
    assert_eq!(EngineKind::Acp.account_var(), None);
}
