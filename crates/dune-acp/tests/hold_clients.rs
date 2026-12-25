mod support;

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use support::{attach, attach_line, config, join, start};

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

#[test]
fn an_attach_without_a_version_is_treated_as_a_probe() {
    let holder = start("read l", config());
    let mut conn = attach_line(&holder.sock, r#"{"dune_hold":"attach","from":0}"#);

    assert!(conn.frame().is_none());

    let mut ok = attach(&holder.sock, 0);

    ok.expect();
    ok.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}

#[test]
fn a_version_beyond_u32_is_refused_with_the_error_frame() {
    let holder = start("read l", config());
    let mut conn = attach_line(
        &holder.sock,
        r#"{"dune_hold":"attach","v":4294967296,"from":0}"#,
    );

    assert_eq!(
        conn.expect()["message"],
        "holder protocol 1 cannot serve v4294967296"
    );

    let mut ok = attach(&holder.sock, 0);

    ok.expect();
    ok.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}

#[test]
fn a_peer_with_another_uid_is_closed_before_any_hello() {
    let mut cfg = config();

    cfg.client_uid = Some(rustix::process::getuid().as_raw() + 1);
    cfg.idle_ttl = Duration::from_secs(1);

    let holder = start("read l", cfg);
    let mut conn = attach(&holder.sock, 0);

    assert!(conn.frame().is_none(), "no hello for a stranger");
    drop(conn);
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        !holder.thread.is_finished(),
        "a stranger cannot end the holder"
    );
    // Nobody allowed can kill it: the idle TTL (no client was ever served) ends it.
    join(holder);
}

#[test]
fn a_peer_with_the_allowed_uid_is_served() {
    let mut cfg = config();

    cfg.client_uid = Some(rustix::process::getuid().as_raw());

    let holder = start("read l", cfg);
    let mut conn = attach(&holder.sock, 0);

    assert_eq!(conn.expect()["dune_hold"], "hello");
    conn.send(r#"{"dune_hold":"kill"}"#);
    join(holder);
}
