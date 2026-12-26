//! Engine installation through Nix: the catalog of engines dune installs, the pinned nixpkgs,
//! and the one-at-a-time install, update and remove into the agent's own profile.

use std::path::{Path, PathBuf};

use crate::policy::PolicyError;

mod command;
pub mod install;
mod lines;
pub mod manifest;
pub mod profile;
pub mod slot;

pub use lines::{Progress, ProgressSink, cap_message};
pub use slot::{EngineSlot, SlotGuard};

/// An engine of the catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineSpec {
    pub id: &'static str,
    pub name: &'static str,
    /// The nixpkgs attribute; `None` when the owner installs the engine by hand.
    pub attr: Option<&'static str>,
    /// The name of its element in the Nix profile.
    pub element: &'static str,
    /// The program it installs.
    pub binary: &'static str,
    /// The arguments that make the program speak ACP.
    pub acp_args: &'static [&'static str],
}

/// The engines dune knows. Antigravity has no attribute yet: it is installed by hand.
pub const CATALOG: [EngineSpec; 3] = [
    EngineSpec {
        id: "claude-code",
        name: "Claude Code",
        attr: Some("claude-code"),
        element: "claude-code",
        binary: "claude",
        acp_args: &[],
    },
    EngineSpec {
        id: "codex",
        name: "Codex",
        attr: Some("codex"),
        element: "codex",
        binary: "codex",
        acp_args: &[],
    },
    EngineSpec {
        id: "antigravity",
        name: "Antigravity",
        attr: None,
        element: "antigravity",
        binary: "agy",
        acp_args: &["acp"],
    },
];

/// The catalog entry for `id`.
pub fn spec(id: &str) -> Option<&'static EngineSpec> {
    CATALOG.iter().find(|spec| spec.id == id)
}

/// The nixpkgs revision of the channel the Docker image ships (`nixos/nix`, pinned by digest in
/// `docker/Dockerfile`; read from its `.git-revision`). Move it with `--nixpkgs`.
pub const DEFAULT_NIXPKGS: &str = "github:NixOS/nixpkgs/ff8c1669a92f2e940794464130164ea73ed8c9a6";

/// Where Nix keeps its profiles.
pub const PROFILES_ROOT: &str = "/nix/var/nix/profiles";

/// `<root>/per-user/<agent_user>/profile`.
pub fn profile_in(root: &Path, agent_user: &str) -> PathBuf {
    root.join("per-user").join(agent_user).join("profile")
}

/// The agent user's profile: `/nix/var/nix/profiles/per-user/<agent_user>/profile`.
pub fn agent_profile(agent_user: &str) -> PathBuf {
    profile_in(Path::new(PROFILES_ROOT), agent_user)
}

/// `^github:NixOS/nixpkgs/[0-9a-f]{40}$`: a revision of nixpkgs and nothing a Nix expression
/// could be broken out of.
pub fn check_nixpkgs(reference: &str) -> Result<(), PolicyError> {
    let revision = reference
        .strip_prefix("github:NixOS/nixpkgs/")
        .unwrap_or_default();
    let valid = revision.len() == 40
        && revision
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));

    if !valid {
        return Err(PolicyError(format!(
            "bad nixpkgs reference {reference:?}: use github:NixOS/nixpkgs/<40 hex digits>"
        )));
    }

    Ok(())
}

/// The catalog entry of an engine dune installs: a catalog id with a nixpkgs attribute.
pub fn check_engine(engine: &str) -> Result<&'static EngineSpec, PolicyError> {
    let spec = spec(engine).ok_or_else(|| PolicyError(format!("unknown engine {engine:?}")))?;

    if spec.attr.is_none() {
        return Err(PolicyError(format!(
            "{} is not in nixpkgs yet: install it by hand",
            spec.name
        )));
    }

    Ok(spec)
}
