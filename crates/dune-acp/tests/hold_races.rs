mod support;

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use dune_acp::hold::{HoldArgs, HoldError};
use serde_json::json;
use support::{attach, attach_line, config, join, pid_alive, start, start_in, wait_for};

#[test]
fn an_agent_that_crashes_reports_its_stderr_tail_to_a_later_attach() {
    let holder = start("echo boom >&2; exit 3", config());

    // Nobody attached when it died: the socket stays so the exit can still be collected.
    wait_for("the agent to be gone", || {
        std::fs::metadata(&holder.sock).is_ok()
    });
    std::thread::sleep(Duration::from_millis(300));

    let mut conn = attach(&holder.sock, 0);
    let frames = conn.until_exit();

    assert_eq!(frames.last().unwrap(), &json!({"exit": "boom"}));
    join(holder);
}

#[test]
fn a_stderr_flood_keeps_only_the_tail() {
    let holder = start(
        "head -c 200000 /dev/zero | tr '\\0' e >&2; echo END >&2",
        config(),
    );
    let mut conn = attach(&holder.sock, 0);
    let frames = conn.until_exit();
    let tail = frames.last().unwrap()["exit"].as_str().unwrap();

    assert!(tail.len() <= 4000, "{}", tail.len());
    assert!(tail.ends_with("END"));
    join(holder);
}

#[test]
fn an_agent_that_exits_takes_its_background_children_along() {
    let holder = start("sleep 1000 & echo $!", config());
    let mut conn = attach(&holder.sock, 0);
    let frames = conn.until_exit();
    let pid: i32 = frames[1]["line"].as_str().unwrap().parse().unwrap();

    wait_for("the leftover to be killed", || !pid_alive(pid));
    join(holder);
}

#[test]
fn a_stdout_flood_keeps_the_journal_within_its_cap() {
    let mut cfg = config();

    cfg.journal_cap = 4096;

    let holder = start(
        "i=1; while [ $i -le 5000 ]; do echo \"flood-line-$i-xxxxxxxxxxxxxxxxxxxx\"; i=$((i+1)); done; read l",
        cfg,
    );
    let mut live = attach(&holder.sock, 0);

    while live.expect().get("seq") != Some(&json!(5000)) {}

    let mut conn = attach(&holder.sock, 0);
    let hello = conn.expect();

    assert_eq!(hello["last"], 5000);
    assert!(hello["oldest"].as_u64().unwrap() > 4800, "{hello}");
    assert_eq!(conn.expect()["seq"], hello["oldest"]);
    conn.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}

#[test]
fn a_client_line_over_the_cap_closes_that_connection_not_the_holder() {
    let holder = start("cat >/dev/null", config());
    let mut conn = attach(&holder.sock, 0);

    conn.expect();

    let chunk = vec![b'x'; 1 << 20];

    // 9 MiB with no newline; the holder stops reading and closes.
    for _ in 0..9 {
        if conn.writer.write_all(&chunk).is_err() {
            break;
        }
    }

    assert!(conn.frame().is_none(), "the flooding client is closed");

    let mut again = attach(&holder.sock, 0);

    assert_eq!(again.expect()["dune_hold"], "hello");
    again.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}

#[test]
fn a_connection_that_is_not_an_attach_is_dropped_and_the_holder_lives() {
    let holder = start("read l", config());
    let mut probe = attach_line(&holder.sock, r#"{"hello":"there"}"#);

    assert!(probe.frame().is_none());

    let mut silent = UnixStream::connect(&holder.sock).unwrap();

    silent.write_all(b"not json\n").unwrap();
    assert_eq!(silent.read(&mut [0u8; 8]).unwrap(), 0);

    let mut conn = attach(&holder.sock, 0);

    conn.expect();
    conn.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}

#[test]
fn unknown_fields_in_the_attach_are_ignored() {
    let holder = start("read l", config());
    let mut conn = attach_line(
        &holder.sock,
        r#"{"dune_hold":"attach","v":1,"from":0,"future":true}"#,
    );

    assert_eq!(conn.expect()["dune_hold"], "hello");
    conn.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}

#[test]
fn a_second_holder_on_a_live_socket_is_refused_and_starts_no_agent() {
    let holder = start("read l", config());
    let marker = holder.dir.path().join("second-agent-ran");
    let second = HoldArgs {
        session: "s2".into(),
        dir: holder.dir.path().to_owned(),
        cwd: holder.dir.path().to_owned(),
        program: "/bin/sh".into(),
        args: vec!["-c".into(), format!("touch {}", marker.display())],
    };
    let result = dune_acp::hold::run_with(second, &config());

    assert!(
        matches!(result, Err(HoldError::AlreadyHeld(_))),
        "{result:?}"
    );
    assert!(!marker.exists());

    let mut conn = attach(&holder.sock, 0);

    conn.expect();
    conn.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}

#[test]
fn a_missing_program_fails_cleanly_and_leaves_no_socket() {
    let dir = tempfile::tempdir().unwrap();
    let args = HoldArgs {
        session: "s".into(),
        dir: dir.path().to_owned(),
        cwd: dir.path().to_owned(),
        program: "/nonexistent/agent".into(),
        args: Vec::new(),
    };
    let result = dune_acp::hold::run_with(args, &config());

    assert!(matches!(result, Err(HoldError::Spawn { .. })), "{result:?}");
    assert!(!dir.path().join("hold.sock").exists());
}

#[test]
fn a_stale_socket_of_a_dead_holder_is_replaced() {
    let dir = tempfile::tempdir().unwrap();

    drop(std::os::unix::net::UnixListener::bind(dir.path().join("hold.sock")).unwrap());

    let holder = start_in(dir, "read l", config());
    let mut conn = attach(&holder.sock, 0);

    assert_eq!(conn.expect()["dune_hold"], "hello");
    conn.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}

#[test]
fn a_regular_file_at_the_socket_path_is_not_removed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("hold.sock");

    std::fs::write(&path, "precious").unwrap();

    let args = HoldArgs {
        session: "s".into(),
        dir: dir.path().to_owned(),
        cwd: dir.path().to_owned(),
        program: "/bin/true".into(),
        args: Vec::new(),
    };
    let result = dune_acp::hold::run_with(args, &config());

    assert!(matches!(result, Err(HoldError::NotSocket(_))), "{result:?}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "precious");
}

#[test]
fn lines_from_a_client_reach_the_agent_stdin_verbatim() {
    let holder = start("read a; read b; echo \"$a|$b\"", config());
    let mut conn = attach(&holder.sock, 0);

    conn.expect();
    conn.send(r#"{"jsonrpc":"2.0","id":1}"#);
    conn.send("second");

    let frames = conn.until_exit();

    assert_eq!(frames[0]["line"], r#"{"jsonrpc":"2.0","id":1}|second"#);
    join(holder);
}
