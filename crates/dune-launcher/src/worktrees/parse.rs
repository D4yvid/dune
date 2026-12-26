//! Pure readers of git's output (and of an attributes file), one per git step of the worktree
//! code.

use std::collections::BTreeSet;
use std::path::PathBuf;

/// The object id on the first line of `stdout`: 40 or 64 lowercase hex digits.
pub fn object_id(stdout: &str) -> Option<String> {
    let line = stdout.lines().next()?.trim();
    let hex = line.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));

    (hex && matches!(line.len(), 40 | 64)).then(|| line.to_owned())
}

/// `git merge-tree --write-tree --name-only --no-messages`: the tree, then the conflicted files,
/// each once, in git's order.
pub fn merge_tree(stdout: &str) -> Option<(String, Vec<String>)> {
    let tree = object_id(stdout)?;
    let mut seen = BTreeSet::new();
    let conflicts = stdout
        .lines()
        .skip(1)
        .take_while(|line| !line.is_empty())
        .filter(|line| seen.insert(*line))
        .map(str::to_owned)
        .collect();

    Some((tree, conflicts))
}

/// The entries of `git status --porcelain`.
pub fn porcelain_count(stdout: &str) -> u32 {
    let lines = stdout.lines().filter(|line| !line.is_empty()).count();

    u32::try_from(lines).unwrap_or(u32::MAX)
}

/// One entry of `git worktree list --porcelain`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    /// The branch checked out there (`refs/heads/` stripped); `None` when detached or bare.
    pub branch: Option<String>,
}

/// `git worktree list --porcelain`: the main worktree first.
pub fn worktree_list(stdout: &str) -> Vec<Worktree> {
    let mut list: Vec<Worktree> = Vec::new();

    for line in stdout.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            list.push(Worktree {
                path: PathBuf::from(path),
                branch: None,
            });
        } else if let (Some(branch), Some(last)) = (line.strip_prefix("branch "), list.last_mut()) {
            last.branch = branch.strip_prefix("refs/heads/").map(str::to_owned);
        }
    }

    list
}

/// `git rev-parse --git-common-dir --show-object-format`: the common dir and the format.
pub fn common_dir_and_format(stdout: &str) -> Option<(&str, &str)> {
    let mut lines = stdout.lines();

    Some((lines.next()?, lines.next()?))
}

/// The empty tree of an object format, whose attributes are none.
pub fn empty_tree(format: &str) -> Option<&'static str> {
    match format {
        "sha1" => Some("4b825dc642cb6eb9a060e54bf8d69288fbee4904"),
        "sha256" => Some("6ef19b41225c5369f1c104d45d8d85efa9b057b53b14b4b9b939dd74decc5321"),
        _ => None,
    }
}

/// The drivers an attributes file names, by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drivers {
    pub filter: BTreeSet<String>,
    pub merge: BTreeSet<String>,
    pub diff: BTreeSet<String>,
}

/// Every `filter=`, `merge=` and `diff=` value anywhere in `text` (patterns and macro lines
/// included: naming too many is harmless). A name outside `[A-Za-z0-9._-]` is refused, since
/// git's `-c <key>=<value>` could not name its config.
pub fn driver_names(text: &str) -> Result<Drivers, String> {
    let mut drivers = Drivers::default();

    for word in text.split_whitespace() {
        let Some((key, name)) = word.split_once('=') else {
            continue;
        };

        let set = match key {
            "filter" => &mut drivers.filter,
            "merge" => &mut drivers.merge,
            "diff" => &mut drivers.diff,
            _ => continue,
        };

        let plain = !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));

        if !plain {
            return Err(format!(
                "the repo's info/attributes names the driver {name:?}"
            ));
        }

        set.insert(name.to_owned());
    }

    Ok(drivers)
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
