//! `work_sync`: merge the base branch into the worktree.

use std::ffi::OsString;
use std::path::Path;

use serde_json::{Value, json};

use crate::git::{command, lent_env};

pub fn schema() -> Value {
    json!({"type": "object", "properties": {}})
}

pub fn run(root: &Path, base: Option<&str>) -> Result<String, String> {
    run_with(root, base, &lent_env())
}

/// [`run`] with the environment lent to git given.
pub fn run_with(
    root: &Path,
    base: Option<&str>,
    lent: &[(OsString, OsString)],
) -> Result<String, String> {
    let Some(base) = base else {
        return Err("this session has no worktree".to_owned());
    };

    if base.starts_with('-') {
        return Err(format!("{base} is not a branch name"));
    }

    let before = git(root, lent, &["rev-parse", "HEAD"])?;
    let merge = git(root, lent, &["merge", "--no-edit", base]);

    match merge {
        Ok(_) => {
            let after = git(root, lent, &["rev-parse", "HEAD"])?;

            Ok(merge_outcome(&before, &after, base))
        }
        Err(failure) => Err(conflicts(root, lent).unwrap_or(failure)),
    }
}

/// What a successful merge did: nothing when `HEAD` did not move.
fn merge_outcome(before: &str, after: &str, base: &str) -> String {
    if before == after {
        "already up to date".to_owned()
    } else {
        format!("merged {base} into the worktree")
    }
}

/// The conflict message, when the failed merge left conflicted files.
fn conflicts(root: &Path, lent: &[(OsString, OsString)]) -> Option<String> {
    let files = git(root, lent, &["diff", "--name-only", "--diff-filter=U"]).ok()?;
    let files: Vec<&str> = files.lines().filter(|line| !line.is_empty()).collect();

    if files.is_empty() {
        return None;
    }

    Some(format!(
        "conflicts in: {}; resolve them in your worktree, then commit",
        files.join(", ")
    ))
}

/// Git's trimmed stdout, or its failure as a message.
fn git(root: &Path, lent: &[(OsString, OsString)], args: &[&str]) -> Result<String, String> {
    let output = command("git".as_ref(), root, lent, args)
        .output()
        .map_err(|err| format!("cannot run git: {err}"))?;

    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned());
    }

    Err(format!(
        "git {} failed: {}",
        args.first().unwrap_or(&""),
        String::from_utf8_lossy(&output.stderr).trim()
    ))
}

#[cfg(test)]
mod tests {
    use super::merge_outcome;

    #[test]
    fn an_unmoved_head_is_up_to_date() {
        assert_eq!(merge_outcome("abc", "abc", "main"), "already up to date");
    }

    #[test]
    fn a_moved_head_is_a_merge() {
        assert_eq!(
            merge_outcome("abc", "def", "main"),
            "merged main into the worktree"
        );
    }
}
