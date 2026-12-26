//! The launcher replies: `{"ok":true,…}` or `{"ok":false,"error":"<code>","message":"…"}`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::json;

/// Why a request failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    Conflict,
    Failed,
    Forbidden,
}

/// One reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Holder {
        socket: PathBuf,
        pid: u32,
    },
    Project {
        path: PathBuf,
    },
    /// The answer to `kill_holder`: whether a holder ran for the session.
    Killed {
        found: bool,
    },
    /// The answer to `create_worktree`: the work dir as the sandbox shows it, and its branch.
    Worktree {
        workdir: PathBuf,
        branch: String,
        /// What the owner should know about the checkout; sent only when there is something.
        warnings: Vec<String>,
    },
    Merged(MergeOutcome),
    /// The answer to `delete_session`: whether an unmerged branch was kept.
    Deleted {
        kept_branch: bool,
    },
    /// The end of an `engine` request that worked.
    Done,
    /// The answer to `build_env`: the store path of the built environment.
    Env {
        path: PathBuf,
    },
    Error {
        error: ErrorCode,
        message: String,
    },
}

/// What `merge_worktree` did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeOutcome {
    /// The merge commit; `None` when nothing was merged (already merged, or conflicts).
    pub commit: Option<String>,
    /// The files both sides changed in ways git cannot merge; nothing changed then.
    pub conflicts: Vec<String>,
    /// The lines of `git status --porcelain` in the session's worktree.
    pub uncommitted: u32,
    /// Whether the merge changed `.dune/packages.nix`.
    pub packages_changed: bool,
    /// What the owner should know about the checkout (LFS pointers); sent only when set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Every field a reply may carry; which ones are set tells the variant.
#[derive(Deserialize)]
struct RawReply {
    ok: bool,
    socket: Option<PathBuf>,
    pid: Option<u32>,
    path: Option<PathBuf>,
    killed: Option<bool>,
    workdir: Option<PathBuf>,
    branch: Option<String>,
    #[serde(default)]
    warnings: Vec<String>,
    merge: Option<MergeOutcome>,
    deleted: Option<bool>,
    done: Option<bool>,
    env: Option<PathBuf>,
    #[serde(default)]
    kept_branch: bool,
    error: Option<ErrorCode>,
    #[serde(default)]
    message: String,
}

impl Reply {
    pub fn error(error: ErrorCode, message: impl Into<String>) -> Self {
        Self::Error {
            error,
            message: message.into(),
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::error(ErrorCode::BadRequest, message)
    }

    pub fn failed(message: impl Into<String>) -> Self {
        Self::error(ErrorCode::Failed, message)
    }

    /// The reply as one line (without the newline).
    pub fn to_line(&self) -> String {
        match self {
            Self::Holder { socket, pid } => json!({"ok": true, "socket": socket, "pid": pid}),
            Self::Project { path } => json!({"ok": true, "path": path}),
            Self::Killed { found } => json!({"ok": true, "killed": found}),
            Self::Worktree {
                workdir,
                branch,
                warnings,
            } => {
                let mut line = json!({"ok": true, "workdir": workdir, "branch": branch});

                if !warnings.is_empty() {
                    line["warnings"] = json!(warnings);
                }

                line
            }
            Self::Merged(outcome) => json!({"ok": true, "merge": outcome}),
            Self::Deleted { kept_branch } => {
                json!({"ok": true, "deleted": true, "kept_branch": kept_branch})
            }
            Self::Done => json!({"ok": true, "done": true}),
            Self::Env { path } => json!({"ok": true, "env": path}),
            Self::Error { error, message } => {
                json!({"ok": false, "error": error, "message": message})
            }
        }
        .to_string()
    }

    /// Reads a reply line; unknown fields are ignored.
    pub fn decode(line: &str) -> Result<Self, String> {
        let raw: RawReply =
            serde_json::from_str(line).map_err(|error| format!("bad launcher reply: {error}"))?;

        match raw {
            RawReply {
                ok: false,
                error: Some(error),
                message,
                ..
            } => Ok(Self::Error { error, message }),
            RawReply {
                ok: true,
                socket: Some(socket),
                pid: Some(pid),
                ..
            } => Ok(Self::Holder { socket, pid }),
            RawReply {
                ok: true,
                path: Some(path),
                ..
            } => Ok(Self::Project { path }),
            RawReply {
                ok: true,
                killed: Some(found),
                ..
            } => Ok(Self::Killed { found }),
            RawReply {
                ok: true,
                workdir: Some(workdir),
                branch: Some(branch),
                warnings,
                ..
            } => Ok(Self::Worktree {
                workdir,
                branch,
                warnings,
            }),
            RawReply {
                ok: true,
                merge: Some(outcome),
                ..
            } => Ok(Self::Merged(outcome)),
            RawReply {
                ok: true,
                deleted: Some(true),
                kept_branch,
                ..
            } => Ok(Self::Deleted { kept_branch }),
            RawReply {
                ok: true,
                done: Some(true),
                ..
            } => Ok(Self::Done),
            RawReply {
                ok: true,
                env: Some(path),
                ..
            } => Ok(Self::Env { path }),
            _ => Err(format!("bad launcher reply: {line}")),
        }
    }
}
