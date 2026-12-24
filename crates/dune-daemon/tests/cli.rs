#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::Write;
use std::process::{Command, Stdio};

use dune_daemon::auth::verify_password;
use dune_store::{Store, owner};

fn set_password(data_dir: &std::path::Path, input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["owner", "set-password", "--stdin", "--data-dir"])
        .arg(data_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();

    child.wait_with_output().unwrap()
}

#[test]
fn set_password_from_stdin() {
    let dir = tempfile::tempdir().unwrap();
    let output = set_password(dir.path(), "smoke-test-pw\n");

    assert!(output.status.success(), "{output:?}");
    let store = Store::open(&dir.path().join("dune.db")).unwrap();
    let reader = store.reader().unwrap();
    let hash = owner::password_hash(&reader).unwrap().unwrap();

    assert!(verify_password("smoke-test-pw", &hash));
}

#[test]
fn set_password_from_stdin_rejects_an_empty_line() {
    let dir = tempfile::tempdir().unwrap();
    let output = set_password(dir.path(), "\n");

    assert!(!output.status.success());
}
