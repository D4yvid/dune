//! Reading users, groups and programs without libc.
#![allow(clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use dune_launcher::users::{find_program, lookup_group, lookup_user};

const PASSWD: &str = "root:x:0:0:root:/root:/bin/sh\n\
    dune:x:900:900::/var/lib/dune:/sbin/nologin\n\
    # a comment\n\
    broken\n\
    dune-agent:x:1000:1000::/home/dune-agent:/sbin/nologin\n";

const GROUP: &str = "root:x:0:\ndune:x:900:\ndune-agent:x:1000:dune\n";

#[test]
fn users_and_groups_are_found_by_name() {
    assert_eq!(lookup_user(PASSWD, "dune"), Some((900, 900)));
    assert_eq!(lookup_user(PASSWD, "dune-agent"), Some((1000, 1000)));
    assert_eq!(lookup_user(PASSWD, "dun"), None);
    assert_eq!(lookup_user(PASSWD, "broken"), None);
    assert_eq!(lookup_group(GROUP, "dune"), Some(900));
    assert_eq!(lookup_group(GROUP, "nobody"), None);
}

#[test]
fn a_program_is_found_on_the_path() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("tool");

    std::fs::write(&program, "#!/bin/sh\n").unwrap();
    std::fs::write(dir.path().join("plain"), "data").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

    let path = format!("/nonexistent:{}", dir.path().display());

    assert_eq!(find_program(&path, "tool"), Some(program));
    assert_eq!(find_program(&path, "missing"), None);
    assert_eq!(find_program(&path, "plain"), None);
    assert_eq!(find_program("", "tool"), None::<PathBuf>);
}
