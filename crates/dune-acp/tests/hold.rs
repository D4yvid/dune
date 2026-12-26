mod support;

use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use serde_json::json;
use support::{attach, attach_for_pid, attach_line, config, join, pid_alive, start, wait_for};

const TWO_LINES: &str = r#"echo '{"n":1}'; echo '{"n":2}'; read l; echo '{"id":99}'"#;

#[test]
fn a_late_attach_gets_the_replay_then_the_exit() {
    // The agent waits for a line before it fails, so the journal is full (and the agent alive)
    // when the late attach comes, whatever the machine load.
    let holder = start(
        r#"echo '{"n":1}'; echo '{"n":2}'; read l; echo oops >&2"#,
        config(),
    );
    let mut early = attach(&holder.sock, 0);

    early.expect();
    assert_eq!(early.expect()["seq"], 1);
    assert_eq!(early.expect()["seq"], 2);
    drop(early);

    let mut conn = attach(&holder.sock, 0);

    conn.send("go");

    let frames = conn.until_exit();

    assert_eq!(
        frames[0],
        json!({"dune_hold": "hello", "v": 1, "oldest": 1, "last": 2})
    );
    assert_eq!(frames[1], json!({"seq": 1, "line": r#"{"n":1}"#}));
    assert_eq!(frames[2], json!({"seq": 2, "line": r#"{"n":2}"#}));
    assert_eq!(frames[3], json!({"exit": "oops"}));
    assert!(
        !holder.sock.exists(),
        "the socket is gone once the exit is delivered"
    );
    join(holder);
}

#[test]
fn a_new_attach_takes_the_slot_and_the_old_connection_closes() {
    let holder = start("read l; echo done", config());
    let mut first = attach(&holder.sock, 0);

    assert_eq!(first.expect()["dune_hold"], "hello");

    let mut second = attach(&holder.sock, 0);

    assert_eq!(second.expect()["dune_hold"], "hello");
    assert!(first.frame().is_none(), "the replaced connection sees EOF");
    second.send("go");

    let frames = second.until_exit();

    assert_eq!(frames[0], json!({"seq": 1, "line": "done"}));
    join(holder);
}

#[test]
fn replay_from_a_seq_returns_only_newer_lines() {
    let holder = start(TWO_LINES, config());
    let mut first = attach(&holder.sock, 0);

    first.expect();
    assert_eq!(first.expect()["seq"], 1);
    assert_eq!(first.expect()["seq"], 2);
    drop(first);

    let mut conn = attach(&holder.sock, 1);

    assert_eq!(conn.expect()["last"], 2);
    assert_eq!(conn.expect(), json!({"seq": 2, "line": r#"{"n":2}"#}));
    conn.send("go");

    let rest = conn.until_exit();

    assert_eq!(rest[0], json!({"seq": 3, "line": r#"{"id":99}"#}));
    join(holder);
}

#[test]
fn the_hello_reports_the_oldest_retained_seq_after_the_journal_drops_lines() {
    let mut cfg = config();

    cfg.journal_cap = 25;

    let holder = start(
        r#"for n in 1 2 3 4 5; do echo "line-number-$n-aaaa"; done"#,
        cfg,
    );

    let mut conn = attach(&holder.sock, 0);
    let frames = conn.until_exit();
    let hello = &frames[0];

    assert_eq!(hello["last"], 5);
    assert!(hello["oldest"].as_u64().unwrap() > 1, "{hello}");
    assert_eq!(frames[1]["seq"], hello["oldest"]);
    join(holder);
}

#[test]
fn kill_ends_the_agent_and_its_children() {
    let holder = start("sleep 1000 & echo $$ $!; read l", config());
    let mut conn = attach(&holder.sock, 0);

    conn.expect();

    let pids = conn.expect()["line"].as_str().unwrap().to_owned();
    let pids: Vec<i32> = pids.split(' ').map(|p| p.parse().unwrap()).collect();

    assert!(pids.iter().all(|pid| pid_alive(*pid)));
    conn.send(r#"{"dune_hold":"kill"}"#);
    wait_for("both pids gone", || pids.iter().all(|pid| !pid_alive(*pid)));
    join(holder);
}

#[test]
fn a_line_over_the_cap_becomes_an_oversized_marker() {
    let holder = start(
        r#"head -c 9000000 /dev/zero | tr '\0' a; echo; echo '{"after":1}'"#,
        config(),
    );

    let mut conn = attach(&holder.sock, 0);
    let frames = conn.until_exit();
    let marker: serde_json::Value =
        serde_json::from_str(frames[1]["line"].as_str().unwrap()).unwrap();

    assert_eq!(
        marker,
        json!({"jsonrpc": "2.0", "method": "_dune/oversized", "params": {"bytes": 9_000_000, "head": "a".repeat(1024)}})
    );

    assert_eq!(frames[2]["line"], r#"{"after":1}"#);
    join(holder);
}

#[test]
fn an_attach_from_a_newer_protocol_is_refused() {
    let holder = start("read l", config());
    let mut conn = attach_line(&holder.sock, r#"{"dune_hold":"attach","v":2,"from":0}"#);

    assert_eq!(
        conn.expect(),
        json!({"dune_hold": "error", "message": "holder protocol 1 cannot serve v2"})
    );
    assert!(conn.frame().is_none(), "closed after the error");

    let mut ok = attach(&holder.sock, 0);

    assert_eq!(ok.expect()["dune_hold"], "hello", "the holder is unharmed");
    ok.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}

#[test]
fn an_idle_holder_kills_its_agent_after_the_ttl() {
    let mut cfg = config();

    cfg.idle_ttl = Duration::from_secs(1);

    let holder = start("echo $$; read l", cfg);
    let (conn, pid) = attach_for_pid(&holder.sock);

    drop(conn);
    assert!(pid_alive(pid));
    wait_for("the agent to be killed", || !pid_alive(pid));
    join(holder);
}

#[test]
fn the_idle_ttl_counts_only_while_no_client_is_attached() {
    let mut cfg = config();

    cfg.idle_ttl = Duration::from_secs(1);

    let holder = start("echo $$; read l", cfg);
    let (conn, pid) = attach_for_pid(&holder.sock);

    std::thread::sleep(Duration::from_millis(1500));
    drop(conn);
    std::thread::sleep(Duration::from_millis(500));
    assert!(pid_alive(pid), "the time spent attached must not count");

    let mut again = attach(&holder.sock, 0);

    again.expect();
    again.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}

#[test]
fn a_finishing_holder_leaves_a_newer_socket_alone() {
    let holder = start("read l; exit 0", config());
    let mut conn = attach(&holder.sock, 0);

    conn.expect();
    std::fs::remove_file(&holder.sock).unwrap();

    let _newer = std::os::unix::net::UnixListener::bind(&holder.sock).unwrap();

    conn.send("go");
    conn.until_exit();
    join_after_exit(&holder);
    assert!(holder.sock.exists(), "the newer socket survived");
}

fn join_after_exit(holder: &support::Holder) {
    wait_for("holder thread", || holder.thread.is_finished());
}

#[test]
fn the_holder_runs_with_umask_022() {
    // The umask is process-wide: this test relies on nextest running each test in its own process.
    let previous = rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o077));
    let holder = start("umask", config());
    let mut conn = attach(&holder.sock, 0);
    let frames = conn.until_exit();

    rustix::process::umask(previous);
    assert_eq!(frames[1]["line"], "0022");
    join(holder);
}

#[test]
fn the_socket_is_mode_0660() {
    let holder = start("read l", config());
    let mode = std::fs::metadata(&holder.sock)
        .unwrap()
        .permissions()
        .mode()
        & 0o777;

    assert_eq!(mode, 0o660);

    let mut conn = attach(&holder.sock, 0);

    conn.expect();
    conn.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}
