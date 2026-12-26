//! The sandbox of `git clone`: the command line, the binds and the CA files it gets.
#![allow(clippy::unwrap_used)]

use std::ffi::OsString;

use dune_launcher::Context;
use dune_launcher::projects::{clone_argv, clone_spec};
use dune_launcher::sandboxed::{GIT_BASE_ARGS, sandboxed_command};
use support::golden::{COMMON, PATH, launcher_context, words};

mod support;

fn clone_command(ctx: &Context) -> Vec<OsString> {
    sandboxed_command(
        ctx,
        &clone_spec(ctx, "demo", |_| None),
        &clone_argv(ctx, "demo", "https://example.com/demo.git"),
    )
}

#[test]
fn the_clone_runs_git_inside_bwrap_as_the_agent() {
    let mut expected =
        words("/usr/bin/setpriv --reuid dune-agent --regid dune-agent --clear-groups /bin/sh -c");

    expected.push("umask 022 && exec \"$@\"".into());
    expected.extend(words(&format!(
        "sh /usr/bin/bwrap {COMMON} \
         --bind /srv/projects/demo /work/demo \
         --chdir /work/demo \
         --setenv HOME /home/dune-agent \
         --setenv PATH {PATH} \
         --setenv GIT_ALLOW_PROTOCOL https:ssh \
         -- /nix/var/nix/profiles/default/bin/git {} \
         clone --quiet -- https://example.com/demo.git /work/demo",
        GIT_BASE_ARGS.join(" ")
    )));

    assert_eq!(clone_command(&launcher_context()), expected);
}

#[test]
fn the_clone_sandbox_binds_no_account_and_no_other_project() {
    let ctx = launcher_context();
    let spec = clone_spec(&ctx, "demo", |_| None);
    let argv = clone_command(&ctx);
    let binds: Vec<_> = argv
        .windows(3)
        .filter(|window| window[0] == "--bind")
        .map(|window| (window[1].clone(), window[2].clone()))
        .collect();

    assert_eq!(spec.account, None);
    assert_eq!(
        binds,
        vec![("/srv/projects/demo".into(), "/work/demo".into())]
    );

    for word in &argv {
        let word = word.to_string_lossy();

        assert!(!word.contains("accounts"), "{word} is bound");
        assert!(!word.contains("CONFIG_DIR"), "{word} is set");
        assert!(
            word != "/srv/projects" && word != "/work",
            "{word} is bound"
        );
    }
}

#[test]
fn the_clone_sandbox_gets_only_the_ca_files_it_can_see() {
    let ctx = launcher_context();
    let nix = "/nix/var/nix/profiles/default/etc/ssl/certs/ca-bundle.crt";
    let inherited = |name: &str| match name {
        "NIX_SSL_CERT_FILE" => Some("/etc/ssl/certs/ca-bundle.crt".into()),
        "SSL_CERT_FILE" => Some(nix.into()),
        "GIT_SSL_CAINFO" => Some("/home/me/ca.crt".into()),
        _ => None,
    };

    let expected: Vec<(String, OsString)> = [
        ("GIT_ALLOW_PROTOCOL", "https:ssh"),
        ("NIX_SSL_CERT_FILE", "/etc/ssl/certs/ca-bundle.crt"),
        ("SSL_CERT_FILE", nix),
    ]
    .map(|(key, value)| (key.to_owned(), value.into()))
    .into();

    assert_eq!(clone_spec(&ctx, "demo", inherited).setenv, expected);

    // Outside the bound paths, or escaping them, a CA file is not passed.
    for path in [
        "/home/me/ca.crt",
        "/etc/ssl/../shadow",
        "etc/ssl/ca",
        "/etc/sslx/ca",
    ] {
        let only = |name: &str| (name == "GIT_SSL_CAINFO").then(|| OsString::from(path));

        assert_eq!(clone_spec(&ctx, "demo", only).setenv.len(), 1, "{path}");
    }
}
