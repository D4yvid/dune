//! What the launcher accepts. Every function here is pure or only reads the filesystem, so the
//! rules are unit-tested without root. Any refusal is a `bad_request`.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use crate::Identity;

/// A refused request, with a message for the daemon.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct PolicyError(pub String);

fn refuse<T>(message: impl Into<String>) -> Result<T, PolicyError> {
    Err(PolicyError(message.into()))
}

/// The only environment keys a request may set.
pub const ALLOWED_ENV: [&str; 2] = ["DUNE_HOLD_IDLE_TTL", "DUNE_HOLD_JOURNAL_CAP"];

/// Where an engine program may live, besides the dune binary itself.
const ENGINE_ROOTS: [&str; 2] = ["/nix/store", "/nix/var/nix/profiles"];

/// `^s_[0-9a-f]{16}$`.
pub fn check_session_id(id: &str) -> Result<(), PolicyError> {
    let hex = id.strip_prefix("s_").unwrap_or_default();
    let valid = hex.len() == 16 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));

    if !valid {
        return refuse(format!("bad session id {id:?}"));
    }

    Ok(())
}

/// `^[a-z0-9][a-z0-9._-]{0,62}$`, for project and account names; `kind` names it in the error.
pub fn check_name(kind: &str, name: &str) -> Result<(), PolicyError> {
    let lead = |b: &u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    let rest = |b: &u8| lead(b) || matches!(b, b'.' | b'_' | b'-');
    let bytes = name.as_bytes();
    let valid = bytes.first().is_some_and(lead) && bytes.len() <= 63 && bytes.iter().all(rest);

    if !valid {
        return refuse(format!(
            "bad {kind} name {name:?}: use 1-63 of a-z, 0-9, '.', '_', '-', starting with a letter or digit"
        ));
    }

    Ok(())
}

/// The canonical path of `path` when it is an existing directory that is a direct child of the
/// projects root, with symlinks resolved. A path with `..` is refused before it is resolved.
pub fn check_import_path(path: &Path, root: &Path) -> Result<PathBuf, PolicyError> {
    let shown = path.display();

    if !path.is_absolute() {
        return refuse(format!("{shown} is not an absolute path"));
    }

    if path.components().any(|part| part == Component::ParentDir) {
        return refuse(format!("{shown} contains '..'"));
    }

    let root = root
        .canonicalize()
        .map_err(|error| PolicyError(format!("the projects root is unusable: {error}")))?;

    let Ok(found) = path.canonicalize() else {
        return refuse(format!("{shown} does not exist"));
    };

    if found.parent() != Some(root.as_path()) {
        return refuse(format!(
            "{shown} is not a folder directly inside {}",
            root.display()
        ));
    }

    if !found.is_dir() {
        return refuse(format!("{shown} is not a folder"));
    }

    Ok(found)
}

/// The canonical directory of project `name`: a valid name, then the import rules. A projects
/// root that cannot be resolved is reported as such, not as an unknown project.
pub fn project_dir(root: &Path, name: &str) -> Result<PathBuf, PolicyError> {
    check_name("project", name)?;

    if let Err(error) = root.canonicalize() {
        return refuse(format!("the projects root is unusable: {error}"));
    }

    check_import_path(&root.join(name), root)
        .map_err(|_| PolicyError(format!("unknown project {name:?}")))
}

/// The folder of the projects root that holds every project's worktrees, one folder each.
pub const WORKTREES_DIR: &str = ".dune-worktrees";

/// The branch of the worktree of `session`.
pub fn worktree_branch(session: &str) -> String {
    format!("dune/{session}")
}

/// `^[A-Za-z0-9][A-Za-z0-9._/-]{0,199}$`, without `..`, `//`, `@{`, a component that starts
/// with `.` or ends with `.lock`, or a trailing `/` or `.`.
pub fn check_branch(name: &str) -> Result<(), PolicyError> {
    let lead = |b: &u8| b.is_ascii_alphanumeric();
    let rest = |b: &u8| lead(b) || matches!(b, b'.' | b'_' | b'/' | b'-');
    let bytes = name.as_bytes();
    let shape = bytes.first().is_some_and(lead) && bytes.len() <= 200 && bytes.iter().all(rest);
    let banned = ["..", "//", "@{", "/.", ".lock/"]
        .iter()
        .any(|part| name.contains(part));
    let ending = name.ends_with('/') || name.ends_with('.') || name.ends_with(".lock");

    if !shape || banned || ending {
        return refuse(format!("bad branch name {name:?}"));
    }

    Ok(())
}

/// The canonical worktrees folder of project `project`: `<canonical root>/.dune-worktrees/
/// <project>`, an existing folder reached without a symlink.
pub fn project_worktrees(root: &Path, project: &str) -> Result<PathBuf, PolicyError> {
    check_name("project", project)?;

    let root = root
        .canonicalize()
        .map_err(|error| PolicyError(format!("the projects root is unusable: {error}")))?;

    exact_dir(root.join(WORKTREES_DIR).join(project))
}

/// The canonical worktree of `session` in project `project`: an existing folder whose
/// canonical path is exactly `<canonical root>/.dune-worktrees/<project>/<session>`.
pub fn worktree_dir(root: &Path, project: &str, session: &str) -> Result<PathBuf, PolicyError> {
    check_session_id(session)?;

    let folder = project_worktrees(root, project)?;

    exact_dir(folder.join(session))
}

/// `path` when it is a folder whose canonical path is itself: no symlink on the way.
fn exact_dir(path: PathBuf) -> Result<PathBuf, PolicyError> {
    let shown = path.display().to_string();

    match path.canonicalize() {
        Ok(found) if found == path && found.is_dir() => Ok(found),
        Ok(_) => refuse(format!("{shown} is not a plain folder")),
        Err(_) => refuse(format!("{shown} does not exist")),
    }
}

/// The agent user must share neither its uid nor its gid with the serve user: agents could
/// otherwise read the database or reach the launcher socket.
pub fn check_users(agent: &Identity, serve: &Identity) -> Result<(), PolicyError> {
    if agent.uid == serve.uid || agent.gid == serve.gid {
        return refuse(format!(
            "the agent user {} ({}:{}) must not share its uid or gid with the serve user {} ({}:{})",
            agent.name, agent.uid, agent.gid, serve.name, serve.uid, serve.gid
        ));
    }

    Ok(())
}

/// `https://<host>…` or `git@<host>:<path>`, without whitespace, control characters or a
/// leading `-` anywhere git or ssh could read it as an option.
pub fn check_clone_url(url: &str) -> Result<(), PolicyError> {
    if url.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return refuse("a clone URL must not be empty or contain whitespace");
    }

    let valid = if let Some(rest) = url.strip_prefix("https://") {
        !rest.is_empty() && !rest.starts_with(['/', '-'])
    } else if let Some(rest) = url.strip_prefix("git@") {
        rest.split_once(':').is_some_and(|(host, path)| {
            !host.is_empty() && !host.starts_with('-') && !path.is_empty() && !path.starts_with('-')
        })
    } else {
        false
    };

    if !valid {
        return refuse(format!(
            "bad clone URL {url:?}: use https://host/path or git@host:path"
        ));
    }

    Ok(())
}

/// The program for `engine_argv[0]`: `dune` is the dune binary; anything else must be an
/// absolute path inside the Nix store or the Nix profiles, without `..`.
pub fn engine_program(argv0: &str, dune_bin: &Path) -> Result<PathBuf, PolicyError> {
    if argv0 == "dune" {
        return Ok(dune_bin.to_path_buf());
    }

    let path = Path::new(argv0);
    let inside = ENGINE_ROOTS.iter().any(|root| path.starts_with(root));
    let clean = path
        .components()
        .all(|part| matches!(part, Component::RootDir | Component::Normal(_)));

    if !path.is_absolute() || !inside || !clean {
        return refuse(format!(
            "bad engine program {argv0:?}: use dune or a path in /nix/store or /nix/var/nix/profiles"
        ));
    }

    Ok(path.to_path_buf())
}

/// The requested environment: only [`ALLOWED_ENV`] keys, each a decimal number.
pub fn check_env(env: &BTreeMap<String, String>) -> Result<(), PolicyError> {
    for (key, value) in env {
        if !ALLOWED_ENV.contains(&key.as_str()) {
            return refuse(format!(
                "env {key} is not allowed: only {}",
                ALLOWED_ENV.join(" and ")
            ));
        }

        let number =
            !value.is_empty() && value.len() <= 20 && value.bytes().all(|b| b.is_ascii_digit());

        if !number {
            return refuse(format!("env {key} must be a number"));
        }
    }

    Ok(())
}

/// Whether `/proc/self/uid_map` maps uid 0 to host uid 0: no user namespace remapping, so
/// container root is host root. Unreadable contents are not reported.
pub fn root_is_host_root(uid_map: &str) -> bool {
    uid_map.lines().any(|line| {
        let fields: Vec<u64> = line
            .split_whitespace()
            .filter_map(|field| field.parse().ok())
            .collect();

        matches!(fields.as_slice(), [0, 0, count] if *count > 0)
    })
}
