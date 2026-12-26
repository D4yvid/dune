//! The sandbox of `nix build` for a package set: the command line, the variables it gets.
#![allow(clippy::unwrap_used)]

use std::ffi::OsString;

use dune_launcher::envs::{build_argv, test_support::build_spec};
use dune_launcher::sandboxed::sandboxed_command;
use support::golden::{COMMON, PATH, launcher_context, words};

mod support;

#[test]
fn the_build_runs_nix_inside_the_project_sandbox_as_the_agent() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = launcher_context();

    ctx.projects_root = dir.path().to_path_buf();
    std::fs::create_dir_all(dir.path().join("demo/.dune")).unwrap();
    std::fs::write(dir.path().join("demo/.dune/packages.nix"), "x").unwrap();

    let root = dir.path().canonicalize().unwrap();
    let ca = |var: &str| (var == "NIX_SSL_CERT_FILE").then(|| OsString::from("/etc/ssl/ca.pem"));
    let spec = build_spec(&ctx, "demo", None, ca).unwrap();
    let argv = build_argv(&ctx.nix, &ctx.nixpkgs, &spec.work_dir());
    let mut expected =
        words("/usr/bin/setpriv --reuid dune-agent --regid dune-agent --clear-groups /bin/sh -c");

    expected.push("umask 022 && exec \"$@\"".into());
    expected.extend(words(&format!(
        "sh /usr/bin/bwrap {COMMON} \
         --bind {}/demo /work/demo \
         --chdir /work/demo \
         --setenv HOME /home/dune-agent \
         --setenv PATH {PATH} \
         --setenv NIXPKGS_ALLOW_UNFREE 1 \
         --setenv NIX_CONFIG",
        root.display()
    )));
    expected.push("extra-experimental-features = nix-command flakes".into());
    expected.extend(words(
        "--setenv NIX_REMOTE daemon --setenv NIX_SSL_CERT_FILE /etc/ssl/ca.pem --",
    ));
    expected.extend(argv.iter().cloned());

    assert_eq!(sandboxed_command(&ctx, &spec, &argv), expected);
}
