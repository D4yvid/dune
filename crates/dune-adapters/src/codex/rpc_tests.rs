//! The JSON-RPC client to `codex app-server`: requests, answers and the close.

use std::process::{Command, Stdio};
use std::sync::Arc;

use super::*;

fn rpc() -> (Rpc, std::process::Child) {
    let mut child = Command::new("/bin/sh")
        .args(["-c", "cat >/dev/null"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();

    (Rpc::new(child.stdin.take().unwrap()), child)
}

type Seen = Arc<Mutex<Vec<Result<Value, String>>>>;

fn recorder() -> (Seen, impl Fn() -> Done) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);

    (seen, move || {
        let sink = Arc::clone(&sink);

        Box::new(move |result| sink.lock().unwrap().push(result))
    })
}

#[test]
fn a_reply_to_a_failed_write_may_reenter_the_client() {
    let mut child = Command::new("/bin/sh")
        .args(["-c", "exit 0"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();

    let rpc = Arc::new(Rpc::new(child.stdin.take().unwrap()));

    child.wait().unwrap();

    let (sender, replied) = mpsc::channel();
    let again = Arc::clone(&rpc);

    std::thread::spawn(move || {
        rpc.request(
            "a",
            json!({}),
            Box::new(move |result| {
                // Takes the pending lock: it must not be held while a reply runs.
                again.close();
                sender.send(result.is_err()).unwrap();
            }),
        );
    });

    assert_eq!(replied.recv_timeout(Duration::from_secs(5)), Ok(true));
}

#[test]
fn a_failed_write_or_a_close_means_the_app_server_is_gone() {
    let (rpc, mut child) = rpc();

    assert!(!rpc.gone());
    rpc.close();
    assert!(rpc.gone());
    child.kill().unwrap();
    child.wait().unwrap();

    let mut dead = Command::new("/bin/sh")
        .args(["-c", "exit 0"])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();

    let broken = Rpc::new(dead.stdin.take().unwrap());

    dead.wait().unwrap();
    broken.notify("initialized");
    assert!(broken.gone());
}

#[test]
fn closing_fails_waiting_and_later_requests() {
    let (rpc, mut child) = rpc();
    let (seen, reply) = recorder();

    rpc.request("a", json!({}), reply());
    rpc.close();
    rpc.request("b", json!({}), reply());

    assert_eq!(
        *seen.lock().unwrap(),
        [Err(EXITED.to_owned()), Err(EXITED.to_owned())]
    );
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn answers_and_errors_reach_their_request() {
    let (rpc, mut child) = rpc();
    let (seen, reply) = recorder();

    rpc.request("a", json!({}), reply());
    rpc.request("b", json!({}), reply());
    rpc.resolve(&json!({"id": 2, "error": {"code": -1, "message": "nope"}}));
    rpc.resolve(&json!({"id": 1, "result": {"ok": true}}));
    rpc.resolve(&json!({"id": 9, "result": {}}));

    assert_eq!(
        *seen.lock().unwrap(),
        [Err("nope".to_owned()), Ok(json!({"ok": true}))]
    );
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_waiting_request_is_known_by_its_method_until_answered() {
    let (rpc, mut child) = rpc();
    let (_, reply) = recorder();

    rpc.request("model/list", json!({}), reply());

    assert_eq!(rpc.method_of(&json!(1)).as_deref(), Some("model/list"));
    assert_eq!(rpc.method_of(&json!(2)), None);

    rpc.resolve(&json!({"id": 1, "result": {}}));

    assert_eq!(rpc.method_of(&json!(1)), None);
    child.kill().unwrap();
    child.wait().unwrap();
}
