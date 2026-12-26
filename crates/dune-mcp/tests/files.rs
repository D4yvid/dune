//! The `find_files` and `read_range` tools and the path policy.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::io::Write;

use serde_json::json;
use support::{call, context, write};

fn find(root: &std::path::Path, args: serde_json::Value) -> (bool, String) {
    call(context(root), "find_files", args)
}

fn read(root: &std::path::Path, args: serde_json::Value) -> (bool, String) {
    call(context(root), "read_range", args)
}

#[test]
fn find_files_matches_a_glob_sorted() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), "src/b.rs", "");
    write(dir.path(), "src/a.rs", "");
    write(dir.path(), "src/sub/c.rs", "");
    write(dir.path(), "README.md", "");
    let (error, text) = find(dir.path(), json!({"pattern": "*.rs"}));

    assert!(!error, "{text}");
    assert_eq!(text, "src/a.rs\nsrc/b.rs\nsrc/sub/c.rs");

    let (_, anchored) = find(dir.path(), json!({"pattern": "src/*.rs"}));

    assert_eq!(anchored, "src/a.rs\nsrc/b.rs");
}

#[test]
fn find_files_respects_gitignore_and_lists_dot_dirs_but_not_dot_git() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), ".gitignore", "target\n");
    write(dir.path(), "target/out.md", "");
    write(dir.path(), ".dune/rules.md", "");
    write(dir.path(), ".git/HEAD.md", "");
    let (_, text) = find(dir.path(), json!({"pattern": "*.md"}));

    assert_eq!(text, ".dune/rules.md");
}

#[test]
fn find_files_stops_at_the_cap_and_says_how_many_were_left_out() {
    let dir = tempfile::tempdir().unwrap();

    for n in 0..30 {
        write(dir.path(), &format!("f{n:02}.txt"), "");
    }
    let (_, text) = find(dir.path(), json!({"pattern": "*.txt", "max_results": 10}));

    assert_eq!(text.lines().count(), 11);
    assert!(text.ends_with("[20 more files not shown; narrow the pattern or path]"));
}

#[test]
fn read_range_numbers_lines_and_reports_the_total() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), "f.txt", "one\ntwo\nthree\nfour");
    let (error, text) = read(dir.path(), json!({"path": "f.txt", "start": 2, "end": 3}));

    assert!(!error, "{text}");
    assert_eq!(text, "2\ttwo\n3\tthree\n[lines 2-3 of 4]");
}

#[test]
fn read_range_stops_at_max_lines() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), "f.txt", &"x\n".repeat(50));
    let (_, text) = read(dir.path(), json!({"path": "f.txt", "max_lines": 5}));

    assert_eq!(text.lines().count(), 6);
    assert!(text.ends_with("[lines 1-5 of 50]"));

    let (_, whole) = read(dir.path(), json!({"path": "f.txt"}));

    assert!(whole.ends_with("[lines 1-50 of 50]"));
}

#[test]
fn a_long_line_is_cut_and_a_huge_line_does_not_load() {
    let dir = tempfile::tempdir().unwrap();

    write(
        dir.path(),
        "f.txt",
        &format!("{}\nafter\n", "y".repeat(5_000_000)),
    );
    let (_, text) = read(dir.path(), json!({"path": "f.txt"}));
    let first = text.lines().next().unwrap();

    assert_eq!(first.chars().count(), "1\t".len() + 301);
    assert!(text.contains("\n2\tafter\n"));
}

#[test]
fn a_binary_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();

    std::fs::write(dir.path().join("b.bin"), b"abc\0def").unwrap();
    let (error, text) = read(dir.path(), json!({"path": "b.bin"}));

    assert!(error);
    assert_eq!(text, "b.bin is a binary file");
}

#[test]
fn paths_outside_the_work_dir_are_refused() {
    let dir = tempfile::tempdir().unwrap();

    std::os::unix::fs::symlink("/", dir.path().join("link")).unwrap();

    for path in ["../x", "/etc/passwd", "link/etc/passwd", "a/../../x"] {
        let (error, text) = read(dir.path(), json!({"path": path}));

        assert!(error, "{path}");
        assert_eq!(text, format!("{path} is outside the work dir"));
    }
}

#[test]
fn a_symlink_that_stays_inside_is_read() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), "real.txt", "hi\n");
    std::os::unix::fs::symlink("real.txt", dir.path().join("alias.txt")).unwrap();
    let (error, text) = read(dir.path(), json!({"path": "alias.txt"}));

    assert!(!error, "{text}");
    assert_eq!(text, "1\thi\n[lines 1-1 of 1]");
}

#[test]
fn a_huge_file_is_read_by_range() {
    let dir = tempfile::tempdir().unwrap();
    let mut file = std::fs::File::create(dir.path().join("huge.txt")).unwrap();
    let chunk = "0123456789abcdef\n".repeat(64 * 1024);
    let chunks = 100;

    for _ in 0..chunks {
        file.write_all(chunk.as_bytes()).unwrap();
    }
    drop(file);
    let total = 64 * 1024 * chunks;
    let (error, text) = read(
        dir.path(),
        json!({"path": "huge.txt", "start": 5, "end": 7}),
    );

    assert!(!error, "{text}");
    assert_eq!(
        text,
        format!(
            "5\t0123456789abcdef\n6\t0123456789abcdef\n7\t0123456789abcdef\n[lines 5-7 of {total}]"
        )
    );
}
