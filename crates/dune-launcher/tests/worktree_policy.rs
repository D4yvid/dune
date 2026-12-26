//! The worktree rules of the launcher's policy: branch names and worktree folders.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use dune_launcher::policy::{
    WORKTREES_DIR, check_branch, project_worktrees, worktree_branch, worktree_dir,
};

const SESSION: &str = "s_0123456789abcdef";

/// A projects root with `alpha/`, `beta/` and the worktree of [`SESSION`] in `alpha`.
fn layout() -> (tempfile::TempDir, PathBuf) {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().join("work");

    for dir in ["alpha", "beta", ".dune-worktrees/alpha/s_0123456789abcdef"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }

    (base, root)
}

#[test]
fn a_session_branch_is_under_dune() {
    assert_eq!(WORKTREES_DIR, ".dune-worktrees");
    assert_eq!(worktree_branch(SESSION), "dune/s_0123456789abcdef");
    assert!(check_branch(&worktree_branch(SESSION)).is_ok());
}

#[test]
fn a_bad_base_name_is_refused() {
    for good in ["main", "feature/x", "v1.2", "a_b-c", "A9"] {
        assert!(check_branch(good).is_ok(), "{good:?} was refused");
    }

    let long = "a".repeat(201);

    for bad in [
        "", "-x", "a..b", "x/", "x.lock", "a@{1}", &long, "a//b", "x.", "/x", ".x", "a b", "a~1",
        "a^", "a:b", "a\\b", "a*", "a?", "a[",
    ] {
        assert!(check_branch(bad).is_err(), "{bad:?} was accepted");
    }

    assert!(check_branch(&"a".repeat(200)).is_ok());
}

#[test]
fn a_worktree_dir_is_its_canonical_path() {
    let (_base, root) = layout();
    let expected = root
        .canonicalize()
        .unwrap()
        .join(".dune-worktrees/alpha")
        .join(SESSION);

    assert_eq!(worktree_dir(&root, "alpha", SESSION).unwrap(), expected);
    assert_eq!(
        project_worktrees(&root, "alpha").unwrap(),
        expected.parent().unwrap()
    );
}

#[test]
fn a_missing_worktree_or_a_bad_name_is_refused() {
    let (_base, root) = layout();

    assert!(worktree_dir(&root, "alpha", "s_00000000000000ff").is_err());
    assert!(worktree_dir(&root, "..", SESSION).is_err());
    assert!(worktree_dir(&root, "alpha", "../alpha").is_err());
    assert!(project_worktrees(&root, "Alpha").is_err());
}

#[test]
fn a_symlinked_worktree_dir_is_refused() {
    let (base, root) = layout();
    let outside = base.path().join("outside");
    let other = "s_00000000000000aa";

    std::fs::create_dir(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, root.join(".dune-worktrees/alpha").join(other)).unwrap();

    assert!(worktree_dir(&root, "alpha", other).is_err());

    // A symlinked project folder of worktrees, or of all worktrees.
    std::os::unix::fs::symlink(root.join(".dune-worktrees/alpha"), root.join("link")).unwrap();
    std::fs::create_dir_all(base.path().join("elsewhere/gamma")).unwrap();
    std::os::unix::fs::symlink(
        base.path().join("elsewhere/gamma"),
        root.join(".dune-worktrees/gamma"),
    )
    .unwrap();

    assert!(project_worktrees(&root, "gamma").is_err());
}

#[test]
fn a_worktree_of_another_project_is_refused() {
    let (_base, root) = layout();
    let beta = root.join(".dune-worktrees/beta");

    std::fs::create_dir_all(&beta).unwrap();
    std::os::unix::fs::symlink(
        root.join(".dune-worktrees/alpha").join(SESSION),
        beta.join(SESSION),
    )
    .unwrap();

    assert!(worktree_dir(&root, "beta", SESSION).is_err());
    assert!(worktree_dir(&root, "alpha", SESSION).is_ok());
}

#[test]
fn a_symlinked_worktrees_root_is_refused() {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().join("work");
    let real = base.path().join("real");

    std::fs::create_dir_all(real.join("alpha").join(SESSION)).unwrap();
    std::fs::create_dir_all(&root).unwrap();
    std::os::unix::fs::symlink(&real, root.join(WORKTREES_DIR)).unwrap();

    assert!(worktree_dir(&root, "alpha", SESSION).is_err());
    assert!(project_worktrees(&root, "alpha").is_err());
    assert!(!Path::new(&root.join("alpha")).exists());
}
