//! The launcher's request policy: every rule, refused and accepted.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use dune_launcher::Identity;
use dune_launcher::policy::{
    check_clone_url, check_env, check_import_path, check_name, check_session_id, check_users,
    engine_program, project_dir, root_is_host_root,
};

/// A projects root with `alpha/` inside, `outside/` next to it, and `root/link` pointing at it.
fn layout() -> (tempfile::TempDir, PathBuf) {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().join("work");

    std::fs::create_dir_all(root.join("alpha/nested")).unwrap();
    std::fs::create_dir(base.path().join("outside")).unwrap();
    std::os::unix::fs::symlink(base.path().join("outside"), root.join("link")).unwrap();
    std::fs::write(root.join("file"), "x").unwrap();

    (base, root)
}

#[test]
fn session_ids_are_s_and_sixteen_hex_digits() {
    assert!(check_session_id("s_0123456789abcdef").is_ok());

    for bad in [
        "",
        "s_0123456789abcde",
        "s_0123456789abcdef0",
        "s_0123456789ABCDEF",
        "x_0123456789abcdef",
        "s_../456789abcdef",
    ] {
        assert!(check_session_id(bad).is_err(), "{bad:?} was accepted");
    }
}

#[test]
fn names_are_lowercase_and_start_with_a_letter_or_digit() {
    for good in ["a", "demo", "my-app_2.0", &"a".repeat(63)] {
        assert!(check_name("project", good).is_ok(), "{good:?} was refused");
    }

    for bad in [
        "",
        ".",
        "..",
        "-x",
        ".hidden",
        "Demo",
        "a/b",
        "a b",
        &"a".repeat(64),
    ] {
        assert!(check_name("project", bad).is_err(), "{bad:?} was accepted");
    }
}

#[test]
fn a_direct_child_of_the_root_is_imported_as_its_canonical_path() {
    let (_base, root) = layout();
    let found = check_import_path(&root.join("alpha"), &root).unwrap();

    assert_eq!(found, root.canonicalize().unwrap().join("alpha"));
}

#[test]
fn a_symlink_out_of_the_projects_root_is_refused() {
    let (_base, root) = layout();

    assert!(check_import_path(&root.join("link"), &root).is_err());
}

#[test]
fn dot_dot_is_refused() {
    let (_base, root) = layout();

    assert!(check_import_path(&root.join("alpha/../alpha"), &root).is_err());
    assert!(check_import_path(&root.join(".."), &root).is_err());
}

#[test]
fn a_nested_path_is_refused() {
    let (_base, root) = layout();

    assert!(check_import_path(&root.join("alpha/nested"), &root).is_err());
}

#[test]
fn the_root_a_missing_folder_a_file_and_a_relative_path_are_refused() {
    let (_base, root) = layout();

    assert!(check_import_path(&root, &root).is_err());
    assert!(check_import_path(&root.join("missing"), &root).is_err());
    assert!(check_import_path(&root.join("file"), &root).is_err());
    assert!(check_import_path(Path::new("alpha"), &root).is_err());
}

#[test]
fn a_project_dir_is_checked_like_an_import() {
    let (_base, root) = layout();

    assert_eq!(
        project_dir(&root, "alpha").unwrap(),
        root.canonicalize().unwrap().join("alpha")
    );
    assert!(project_dir(&root, "link").is_err());
    assert!(project_dir(&root, "missing").is_err());
    assert!(project_dir(&root, "..").is_err());
}

#[test]
fn https_and_scp_like_urls_are_accepted() {
    for good in [
        "https://github.com/ry-diffusion/moe",
        "https://example.com/a/b.git",
        "git@github.com:D4yvid/dune.git",
    ] {
        assert!(check_clone_url(good).is_ok(), "{good:?} was refused");
    }
}

#[test]
fn an_option_looking_url_is_refused() {
    for bad in [
        "-uhttps://x",
        "--upload-pack=touch /tmp/p",
        "-",
        "http://example.com/a",
        "file:///etc",
        "ext::sh -c touch% /tmp/p",
        "https://exa mple.com/a",
        "https://example.com/a\n",
        "https://",
        "git@host",
        "git@:path",
        "git@-oProxyCommand=x:path",
        "/local/path",
    ] {
        assert!(check_clone_url(bad).is_err(), "{bad:?} was accepted");
    }
}

#[test]
fn the_engine_is_dune_or_a_nix_path() {
    let dune = Path::new("/usr/local/bin/dune");

    assert_eq!(engine_program("dune", dune).unwrap(), dune);
    assert_eq!(
        engine_program("/nix/store/abc-claude/bin/claude", dune).unwrap(),
        Path::new("/nix/store/abc-claude/bin/claude")
    );
    assert!(engine_program("/nix/var/nix/profiles/default/bin/codex", dune).is_ok());

    for bad in [
        "",
        "sh",
        "/bin/sh",
        "./dune",
        "/nix/store/../../bin/sh",
        "/nix/storefoo/bin/x",
        "/nix/var/nix/profiles/../daemon-socket/socket",
    ] {
        assert!(engine_program(bad, dune).is_err(), "{bad:?} was accepted");
    }
}

#[test]
fn the_holder_limits_are_the_only_env_keys() {
    let env = BTreeMap::from([
        ("DUNE_HOLD_IDLE_TTL".to_owned(), "600".to_owned()),
        ("DUNE_HOLD_JOURNAL_CAP".to_owned(), "1048576".to_owned()),
    ]);

    assert!(check_env(&env).is_ok());
    assert!(check_env(&BTreeMap::new()).is_ok());

    let not_a_number = BTreeMap::from([("DUNE_HOLD_IDLE_TTL".to_owned(), "1; x".to_owned())]);

    assert!(check_env(&not_a_number).is_err());
}

#[test]
fn a_password_variable_in_env_is_refused() {
    for key in [
        "DUNE_SERVER_PASSWORD",
        "DUNE_SERVER_PASSWORD_FILE",
        "CLAUDE_CONFIG_DIR",
        "LD_PRELOAD",
        "PATH",
    ] {
        let env = BTreeMap::from([(key.to_owned(), "1".to_owned())]);

        assert!(check_env(&env).is_err(), "{key} was accepted");
    }
}

#[test]
fn an_identity_uid_map_is_reported_as_host_root() {
    assert!(root_is_host_root("         0          0 4294967295\n"));
    assert!(root_is_host_root("0 0 1\n1000 1000 1\n"));
    assert!(!root_is_host_root("         0     100000      65536\n"));
    assert!(!root_is_host_root("1000 1000 1\n"));
    assert!(!root_is_host_root(""));
    assert!(!root_is_host_root("garbage"));
}

#[test]
fn an_unusable_root_is_not_an_unknown_project() {
    let (base, root) = layout();
    let missing_root = base.path().join("gone");

    assert!(
        project_dir(&root, "missing")
            .unwrap_err()
            .0
            .contains("unknown project")
    );

    let error = project_dir(&missing_root, "alpha").unwrap_err().0;

    assert!(error.contains("the projects root is unusable"), "{error}");
}

#[test]
fn the_agent_and_serve_users_must_not_share_ids() {
    let user = |uid, gid| Identity {
        name: "u".to_owned(),
        uid,
        gid,
    };

    assert!(check_users(&user(1000, 1000), &user(900, 900)).is_ok());
    assert!(check_users(&user(900, 1000), &user(900, 900)).is_err());
    assert!(check_users(&user(1000, 900), &user(900, 900)).is_err());
}
