//! The golden pieces of bwrap command lines, shared by the sandbox tests.

use std::ffi::OsString;
use std::path::PathBuf;

use dune_launcher::{Context, Holders, Identity, Pending};

pub fn words(line: &str) -> Vec<OsString> {
    line.split_whitespace().map(OsString::from).collect()
}

/// The part every session shares: namespaces, the Nix store, a fresh /proc, a private /tmp and
/// home, the dune binary and the files name resolution and TLS need.
pub const COMMON: &str = "--die-with-parent --unshare-pid --unshare-ipc --unshare-uts --new-session \
    --ro-bind /nix/store /nix/store \
    --ro-bind /nix/var/nix/profiles /nix/var/nix/profiles \
    --bind-try /nix/var/nix/daemon-socket /nix/var/nix/daemon-socket \
    --proc /proc --dev /dev \
    --tmpfs /tmp --tmpfs /home/dune-agent \
    --ro-bind /usr/local/bin/dune /usr/local/bin/dune \
    --ro-bind-try /etc/passwd /etc/passwd \
    --ro-bind-try /etc/group /etc/group \
    --ro-bind-try /etc/resolv.conf /etc/resolv.conf \
    --ro-bind-try /etc/hosts /etc/hosts \
    --ro-bind-try /etc/nsswitch.conf /etc/nsswitch.conf \
    --ro-bind-try /etc/ssl /etc/ssl";

pub const PATH: &str =
    "/nix/var/nix/profiles/per-user/dune-agent/profile/bin:/nix/var/nix/profiles/default/bin";

/// A launcher context with the production layout; nothing in it runs.
pub fn launcher_context() -> Context {
    let agent = Identity {
        name: "dune-agent".to_owned(),
        uid: 990,
        gid: 990,
    };

    Context {
        projects_root: PathBuf::from("/srv/projects"),
        agent_home: PathBuf::from("/home/dune-agent"),
        dune_bin: PathBuf::from("/usr/local/bin/dune"),
        mcp_dir: PathBuf::from("/run/dune-mcp"),
        agent: agent.clone(),
        serve: agent,
        setpriv: PathBuf::from("/usr/bin/setpriv"),
        bwrap: PathBuf::from("/usr/bin/bwrap"),
        sh: PathBuf::from("/bin/sh"),
        git: PathBuf::from("/nix/var/nix/profiles/default/bin/git"),
        nix: PathBuf::from("/nix/var/nix/profiles/default/bin/nix"),
        nixpkgs: dune_launcher::engines::DEFAULT_NIXPKGS.to_owned(),
        profiles_root: PathBuf::from(dune_launcher::engines::PROFILES_ROOT),
        engine_slot: dune_launcher::engines::EngineSlot::default(),
        envs_dir: PathBuf::from("/nix/var/nix/gcroots/dune/envs"),
        holders: Holders::default(),
        pending: Pending::default(),
    }
}
