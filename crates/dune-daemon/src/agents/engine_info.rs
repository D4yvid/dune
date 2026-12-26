//! What the daemon says about an engine: its catalog entry, its state in the agent's Nix profile
//! (or on `PATH` when nothing manages it), and the mapping between wire kinds and catalog ids.

use std::path::{Path, PathBuf};

use dune_launcher::engines::manifest::Installed;
use dune_launcher::engines::{CATALOG, EngineSpec};
use dune_proto::model::engine::{EngineInfo, EngineState};
use dune_proto::model::session::EngineKind;

/// The catalog id of an engine kind; `None` for kinds outside the catalog.
pub(super) fn id_of(kind: EngineKind) -> Option<&'static str> {
    match kind {
        EngineKind::ClaudeCode => Some("claude-code"),
        EngineKind::Codex => Some("codex"),
        EngineKind::Antigravity => Some("antigravity"),
        EngineKind::AcpCommand | EngineKind::Unknown => None,
    }
}

pub(super) fn kind_of(spec: &EngineSpec) -> EngineKind {
    match spec.id {
        "claude-code" => EngineKind::ClaudeCode,
        "codex" => EngineKind::Codex,
        _ => EngineKind::Antigravity,
    }
}

/// The engine `spec` in `state`.
pub(super) fn info(
    spec: &EngineSpec,
    state: EngineState,
    version: Option<String>,
    message: Option<String>,
) -> EngineInfo {
    EngineInfo {
        engine: kind_of(spec),
        name: spec.name.to_owned(),
        package: spec.attr.map(str::to_owned),
        state,
        version,
        message,
    }
}

/// The elements of the profile's `manifest.json` (a regular file, at most 1 MiB); a missing or
/// refused file lists nothing.
pub(super) async fn read_manifest(profile: &Path) -> Vec<Installed> {
    let profile = profile.to_path_buf();

    tokio::task::spawn_blocking(move || dune_launcher::engines::profile::read_manifest(&profile))
        .await
        .unwrap_or_default()
}

/// The version of `spec` when the manifest lists it.
pub(super) fn listed<'a>(spec: &EngineSpec, manifest: &'a [Installed]) -> Option<&'a Installed> {
    manifest.iter().find(|item| item.element == spec.element)
}

/// An engine dune manages: installed when the manifest lists it, absent otherwise. An engine
/// without a nixpkgs attribute is the owner's own (see [`by_hand`]).
pub(super) fn managed(spec: &EngineSpec, manifest: &[Installed], dirs: &[PathBuf]) -> EngineInfo {
    if spec.attr.is_none() {
        return by_hand(spec, dirs);
    }

    match listed(spec, manifest) {
        Some(item) => info(spec, EngineState::Installed, item.version.clone(), None),
        None => info(spec, EngineState::Absent, None, None),
    }
}

/// An engine nothing manages: `manual`, and `installed` when its binary is in one of `dirs`.
pub(super) fn by_hand(spec: &EngineSpec, dirs: &[PathBuf]) -> EngineInfo {
    let found = dirs.iter().any(|dir| dir.join(spec.binary).is_file());
    let state = if found {
        EngineState::Installed
    } else {
        EngineState::Manual
    };

    info(spec, state, None, None)
}

/// The whole catalog. With `manifest` (Nix manages engines) each is read from it; without, each
/// is detected in `dirs`.
pub(super) fn catalog(manifest: Option<&[Installed]>, dirs: &[PathBuf]) -> Vec<EngineInfo> {
    CATALOG
        .iter()
        .map(|spec| match manifest {
            Some(manifest) => managed(spec, manifest, dirs),
            None => by_hand(spec, dirs),
        })
        .collect()
}

/// The folders of a `PATH` value.
pub(super) fn path_dirs(path: &str) -> Vec<PathBuf> {
    std::env::split_paths(path).collect()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn bin_dir(binary: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(binary);

        std::fs::write(&path, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();

        dir
    }

    #[test]
    fn without_nix_an_engine_is_manual_and_installed_when_its_binary_is_on_the_path() {
        let dir = bin_dir("codex");
        let path = std::env::join_paths([dir.path()]).unwrap();
        let engines = catalog(None, &path_dirs(path.to_str().unwrap()));
        let states: Vec<_> = engines.iter().map(|engine| engine.state).collect();

        assert_eq!(
            states,
            [
                EngineState::Manual,
                EngineState::Installed,
                EngineState::Manual
            ]
        );
    }

    #[test]
    fn an_engine_without_an_attr_is_detected_even_when_nix_manages_the_rest() {
        let dir = bin_dir("agy");
        let engines = catalog(Some(&[]), &[dir.path().to_path_buf()]);
        let states: Vec<_> = engines.iter().map(|engine| engine.state).collect();

        assert_eq!(
            states,
            [
                EngineState::Absent,
                EngineState::Absent,
                EngineState::Installed
            ]
        );
    }
}
