//! Reading users, groups and programs without libc.
#![allow(clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use dune_launcher::Identity;
use dune_launcher::users::{
    DirOwner, find_program, lookup_home, lookup_user, make_mcp_dir, mcp_dir_owner,
};

const PASSWD: &str = "root:x:0:0:root:/root:/bin/sh\n\
    dune:x:900:900::/var/lib/dune:/sbin/nologin\n\
    # a comment\n\
    broken\n\
    dune-agent:x:1000:1000::/home/dune-agent:/sbin/nologin\n";

#[test]
fn users_are_found_by_name() {
    assert_eq!(lookup_user(PASSWD, "dune"), Some((900, 900)));
    assert_eq!(lookup_user(PASSWD, "dune-agent"), Some((1000, 1000)));
    assert_eq!(lookup_user(PASSWD, "dun"), None);
    assert_eq!(lookup_user(PASSWD, "broken"), None);
}

#[test]
fn a_users_home_is_found_by_name() {
    assert_eq!(
        lookup_home(PASSWD, "dune"),
        Some(PathBuf::from("/var/lib/dune"))
    );
    assert_eq!(lookup_home(PASSWD, "root"), Some(PathBuf::from("/root")));
    assert_eq!(lookup_home(PASSWD, "broken"), None);
    assert_eq!(lookup_home("x:x:1:1::\n", "x"), None);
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

#[test]
fn the_mcp_dir_is_owned_by_serve_with_the_agent_group_setgid() {
    let serve = Identity {
        name: "dune".to_owned(),
        uid: 900,
        gid: 900,
    };
    let agent = Identity {
        name: "dune-agent".to_owned(),
        uid: 1000,
        gid: 1001,
    };

    assert_eq!(
        mcp_dir_owner(&serve, &agent),
        DirOwner {
            uid: 900,
            gid: 1001,
            mode: 0o2750
        }
    );
}

fn mine() -> DirOwner {
    DirOwner {
        uid: rustix::process::geteuid().as_raw(),
        gid: rustix::process::getegid().as_raw(),
        mode: 0o2750,
    }
}

#[test]
fn make_mcp_dir_applies_the_owner_and_mode_to_the_folder() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("run/dune-mcp");

    make_mcp_dir(&dir, mine()).unwrap();

    let meta = std::fs::metadata(&dir).unwrap();

    assert_eq!(meta.permissions().mode() & 0o7777, 0o2750);
}

#[test]
fn make_mcp_dir_refuses_a_symlink_at_the_path() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("elsewhere");
    let link = root.path().join("dune-mcp");

    std::fs::create_dir(&target).unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink(&target, &link).unwrap();

    assert!(make_mcp_dir(&link, mine()).is_err());
    assert_eq!(
        std::fs::metadata(&target).unwrap().permissions().mode() & 0o7777,
        0o755,
        "the target was changed"
    );
}
