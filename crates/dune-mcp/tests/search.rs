//! The `search` tool.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use serde_json::json;
use support::{call, context, write};

fn search(root: &std::path::Path, args: serde_json::Value) -> (bool, String) {
    call(context(root), "search", args)
}

#[test]
fn search_returns_file_line_and_match() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), "src/a.rs", "fn one() {}\nfn needle() {}\n");
    let (error, text) = search(dir.path(), json!({"pattern": "needle"}));

    assert!(!error, "{text}");
    assert_eq!(text, "src/a.rs:2:fn needle() {}");
}

#[test]
fn search_respects_gitignore_and_skips_dot_git_only() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), ".gitignore", "ignored.txt\n");
    write(dir.path(), "ignored.txt", "needle\n");
    write(dir.path(), ".dune/rules.md", "needle\n");
    write(dir.path(), ".github/ci.yml", "needle\n");
    write(dir.path(), ".git/config", "needle\n");
    let (_, text) = search(dir.path(), json!({"pattern": "needle"}));

    assert_eq!(text, ".dune/rules.md:1:needle\n.github/ci.yml:1:needle");
}

#[test]
fn context_lines_are_marked_with_dashes() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), "f.txt", "before\nneedle\nafter\n");
    let (_, text) = search(dir.path(), json!({"pattern": "needle", "context": 1}));

    assert_eq!(text, "f.txt-1-before\nf.txt:2:needle\nf.txt-3-after");
}

#[test]
fn results_stop_at_the_cap_and_say_how_many_were_left_out() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), "many.txt", &"needle\n".repeat(600));
    let (error, text) = search(dir.path(), json!({"pattern": "needle"}));

    assert!(!error);
    assert_eq!(text.lines().filter(|l| l.contains(":needle")).count(), 100);
    assert!(
        text.ends_with("[500 more matches not shown; narrow the pattern or path]"),
        "{}",
        text.lines().last().unwrap()
    );
}

#[test]
fn the_count_of_left_out_matches_stops_at_ten_thousand() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), "many.txt", &"needle\n".repeat(12_000));
    let (_, text) = search(dir.path(), json!({"pattern": "needle", "max_results": 10}));

    assert!(text.ends_with("[10000+ more matches not shown; narrow the pattern or path]"));
}

#[test]
fn output_stops_at_256_kib_and_says_how_many_were_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let line = format!("needle {}\n", "\u{1d538}".repeat(300));

    write(dir.path(), "big.txt", &line.repeat(400));
    let (_, text) = search(dir.path(), json!({"pattern": "needle", "max_results": 500}));
    let (body, note) = text.rsplit_once('\n').unwrap();

    assert!(body.len() <= 256 * 1024, "{}", body.len());
    assert!(note.contains("more matches not shown"), "{note}");
    assert!(text.lines().count() < 400);
}

#[test]
fn a_long_line_is_cut_to_300_chars() {
    let dir = tempfile::tempdir().unwrap();

    write(
        dir.path(),
        "long.txt",
        &format!("needle{}\n", "x".repeat(2000)),
    );
    let (_, text) = search(dir.path(), json!({"pattern": "needle"}));
    let shown = text.strip_prefix("long.txt:1:").unwrap();

    assert_eq!(shown.chars().count(), 301);
    assert!(shown.ends_with('…'));
}

#[test]
fn a_bad_regex_is_a_tool_error() {
    let dir = tempfile::tempdir().unwrap();
    let (error, text) = search(dir.path(), json!({"pattern": "(unclosed"}));

    assert!(error);
    assert!(text.contains("regex"), "{text}");
}

#[test]
fn fixed_strings_are_not_regexes() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), "f.txt", "a.b\naxb\n");
    let (_, text) = search(dir.path(), json!({"pattern": "a.b", "fixed": true}));

    assert_eq!(text, "f.txt:1:a.b");
}

#[test]
fn glob_ignore_case_path_and_binary_files_are_honored() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), "a/x.rs", "Needle\n");
    write(dir.path(), "a/x.md", "Needle\n");
    write(dir.path(), "b/y.rs", "Needle\n");
    std::fs::write(dir.path().join("a/bin.rs"), b"\0Needle\n").unwrap();
    let args = json!({"pattern": "needle", "ignore_case": true, "glob": "*.rs", "path": "a"});
    let (error, text) = search(dir.path(), args);

    assert!(!error, "{text}");
    assert_eq!(text, "a/x.rs:1:Needle");
}

#[test]
fn a_path_outside_the_work_dir_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (error, text) = search(dir.path(), json!({"pattern": "x", "path": "../x"}));

    assert!(error);
    assert_eq!(text, "../x is outside the work dir");
}

#[test]
fn no_match_says_so() {
    let dir = tempfile::tempdir().unwrap();

    write(dir.path(), "f.txt", "hello\n");
    let (error, text) = search(dir.path(), json!({"pattern": "absent"}));

    assert!(!error);
    assert_eq!(text, "no matches");
}

#[test]
fn files_skipped_for_a_line_over_the_heap_limit_are_counted_in_the_note() {
    let dir = tempfile::tempdir().unwrap();
    let huge = format!("needle {}\n", "x".repeat(9 * 1024 * 1024));

    write(dir.path(), "a.txt", &huge);
    write(dir.path(), "b.txt", &huge);
    write(dir.path(), "c.txt", "needle\n");
    let (error, text) = search(dir.path(), json!({"pattern": "needle"}));

    assert!(!error);
    assert_eq!(text, "c.txt:1:needle\n[2 files skipped: a line over 8 MiB]");

    let (_, only) = search(dir.path(), json!({"pattern": "needle", "glob": "a.txt"}));

    assert_eq!(only, "no matches\n[1 file skipped: a line over 8 MiB]");
}
