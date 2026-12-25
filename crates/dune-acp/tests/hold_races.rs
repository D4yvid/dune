mod support;

use dune_acp::hold::{HoldArgs, HoldError};
use serde_json::json;
use support::{attach, config, join, pid_alive, start, start_in, wait_for};

#[test]
fn an_agent_that_crashes_reports_its_stderr_tail_to_a_later_attach() {
    let holder = start("echo boom >&2; echo $$ > pid.txt; exit 3", config());
    let pid_file = holder.dir.path().join("pid.txt");

    // Nobody attached when it died: the socket stays so the exit can still be collected.
    wait_for("the agent to write its pid", || {
        std::fs::read_to_string(&pid_file).is_ok_and(|text| text.ends_with('\n'))
    });

    let pid: i32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();

    wait_for("the agent to be gone", || !pid_alive(pid));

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
fn invalid_utf8_from_the_agent_is_forwarded_converted_and_capped_on_the_converted_size() {
    // 3 MiB of invalid bytes: under the cap raw, 9 MiB once each becomes U+FFFD.
    let holder = start(
        "head -c 3145728 /dev/zero | tr '\\0' '\\377'; echo; echo ok",
        config(),
    );

    let mut conn = attach(&holder.sock, 0);
    let frames = conn.until_exit();
    let marker: serde_json::Value =
        serde_json::from_str(frames[1]["line"].as_str().unwrap()).unwrap();

    assert_eq!(marker["method"], "_dune/oversized");

    assert_eq!(marker["params"]["bytes"], 9_437_184);
    assert_eq!(frames[2]["line"], "ok");
    join(holder);
}
