//! Engine installs through Nix, pure parts: the catalog, the argv of every step, the pinned
//! nixpkgs, the manifest and the wire format. Nothing here runs nix.
#![allow(clippy::unwrap_used)]

mod support;

use std::ffi::OsString;
use std::path::Path;

use dune_launcher::engines::install::{engine_env, rollback_step, steps};
use dune_launcher::engines::manifest::installed;
use dune_launcher::engines::{DEFAULT_NIXPKGS, agent_profile, check_nixpkgs, spec};
use dune_launcher::protocol::{EngineAction, ErrorCode, Reply};
use dune_launcher::{LauncherConfig, run};
use support::golden::launcher_context;
use support::nix::engine;

const PROFILE: &str = "/nix/var/nix/profiles/per-user/dune-agent/profile";

fn argv(words: &[&str]) -> Vec<OsString> {
    words.iter().map(OsString::from).collect()
}

#[test]
fn spec_finds_catalog_ids_and_nothing_else() {
    assert_eq!(spec("codex").unwrap().binary, "codex");
    assert_eq!(spec("claude-code").unwrap().binary, "claude");
    assert_eq!(spec("antigravity").unwrap().acp_args, ["acp"]);
    assert!(spec("vim").is_none());
}

#[test]
fn install_runs_nix_profile_add_as_the_agent_with_its_home() {
    let ctx = launcher_context();
    let planned = steps(&ctx, spec("claude-code").unwrap(), EngineAction::Install);
    let installable = format!("{DEFAULT_NIXPKGS}#claude-code");
    let mut expected = argv(&[
        "/usr/bin/setpriv",
        "--reuid",
        "dune-agent",
        "--regid",
        "dune-agent",
        "--clear-groups",
        "/bin/sh",
        "-c",
        "umask 022 && exec \"$@\"",
        "sh",
        "/nix/var/nix/profiles/default/bin/nix",
        "profile",
        "add",
        "--impure",
        "--profile",
        PROFILE,
    ]);

    expected.push(installable.into());

    assert_eq!(planned, vec![expected]);

    let env = engine_env(&ctx, |_: &str| None);

    assert_eq!(
        env,
        vec![
            ("PATH".into(), "/nix/var/nix/profiles/default/bin".into()),
            ("HOME".into(), "/home/dune-agent".into()),
            ("USER".into(), "dune-agent".into()),
            ("GIT_TERMINAL_PROMPT".into(), "0".into()),
            ("NIXPKGS_ALLOW_UNFREE".into(), "1".into()),
        ]
    );
}

#[test]
fn the_profile_path_follows_the_agent_user() {
    let mut ctx = launcher_context();

    ctx.agent.name = "other".to_owned();

    let planned = steps(&ctx, spec("codex").unwrap(), EngineAction::Install);

    assert!(
        planned[0]
            .iter()
            .any(|word| word == "/nix/var/nix/profiles/per-user/other/profile")
    );
    assert_eq!(
        agent_profile("other"),
        Path::new("/nix/var/nix/profiles/per-user/other/profile")
    );
}

#[test]
fn update_removes_then_adds_from_the_pin_and_remove_uses_the_element_name() {
    let ctx = launcher_context();
    let codex = spec("codex").unwrap();
    let update = steps(&ctx, codex, EngineAction::Update);
    let tail = |step: &Vec<OsString>| -> Vec<String> {
        step[11..]
            .iter()
            .map(|word| word.to_string_lossy().into_owned())
            .collect()
    };

    assert_eq!(update.len(), 2);
    assert_eq!(
        tail(&update[0]),
        ["profile", "remove", "--profile", PROFILE, "codex"]
    );
    assert_eq!(
        tail(&update[1]),
        [
            "profile",
            "add",
            "--impure",
            "--profile",
            PROFILE,
            &format!("{DEFAULT_NIXPKGS}#codex"),
        ]
    );

    let remove = steps(&ctx, codex, EngineAction::Remove);

    assert_eq!(remove.len(), 1);
    assert_eq!(tail(&remove[0]), tail(&update[0]));
    assert_eq!(
        rollback_step(&ctx, 5)[11..],
        argv(&["profile", "rollback", "--profile", PROFILE, "--to", "5"])[..]
    );
}

#[test]
fn the_nixpkgs_pin_is_a_full_revision_of_nixos_nixpkgs() {
    assert!(check_nixpkgs(DEFAULT_NIXPKGS).is_ok());

    for bad in [
        "nixpkgs",
        "github:NixOS/nixpkgs/nixos-unstable",
        "github:NixOS/nixpkgs/ABCDEF0123456789abcdef0123456789abcdef01",
        "github:NixOS/nixpkgs/ff8c1669a92f2e940794464130164ea73ed8c9a",
        "github:other/nixpkgs/ff8c1669a92f2e940794464130164ea73ed8c9a6",
        "github:NixOS/nixpkgs/ff8c1669a92f2e940794464130164ea73ed8c9a6#x",
    ] {
        assert!(check_nixpkgs(bad).is_err(), "{bad}");
    }
}

#[tokio::test]
async fn a_bad_nixpkgs_ref_is_refused_at_start() {
    for bad in ["nixpkgs", "github:NixOS/nixpkgs/nixos-unstable"] {
        let config = LauncherConfig {
            serve_user: "dune".into(),
            agent_user: "dune-agent".into(),
            socket: "/nonexistent/launcher.sock".into(),
            projects_root: "/nonexistent".into(),
            agent_home: "/nonexistent".into(),
            dune_bin: "/nonexistent".into(),
            mcp_dir: "/nonexistent".into(),
            nixpkgs: bad.to_owned(),
            envs_dir: "/nonexistent".into(),
            data_dir: None,
            serve_args: Vec::new(),
        };
        let error = run(config).await.unwrap_err().to_string();

        assert!(error.contains("nixpkgs"), "{error}");
    }
}

#[test]
fn only_certificate_files_the_sandbox_shows_reach_nix() {
    let ctx = launcher_context();
    let env = engine_env(&ctx, |var: &str| match var {
        "NIX_SSL_CERT_FILE" => Some("/etc/ssl/certs/ca-bundle.crt".into()),
        "SSL_CERT_FILE" => Some("/tmp/evil.crt".into()),
        _ => None,
    });

    assert_eq!(
        env[5..],
        [(
            "NIX_SSL_CERT_FILE".into(),
            "/etc/ssl/certs/ca-bundle.crt".into()
        )]
    );
}

#[test]
fn the_manifest_lists_installed_engines_with_versions() {
    let object = r#"{"version":3,"elements":{
        "claude-code":{"active":true,"attrPath":"legacyPackages.x86_64-linux.claude-code",
          "storePaths":["/nix/store/abcdfghijklmnpqrsvwxyz0123456789-claude-code-2.1.331"]},
        "codex":{"active":true,"storePaths":["/nix/store/abcdfghijklmnpqrsvwxyz0123456789-codex-0.171.0"]},
        "odd":{"storePaths":[]}}}"#;
    let mut found = installed(object);

    found.sort_by(|a, b| a.element.cmp(&b.element));

    let pairs: Vec<(&str, Option<&str>)> = found
        .iter()
        .map(|item| (item.element.as_str(), item.version.as_deref()))
        .collect();

    assert_eq!(
        pairs,
        [
            ("claude-code", Some("2.1.331")),
            ("codex", Some("0.171.0")),
            ("odd", None)
        ]
    );

    let array = r#"{"version":2,"elements":[
        {"attrPath":"legacyPackages.aarch64-linux.codex",
         "storePaths":["/nix/store/abcdfghijklmnpqrsvwxyz0123456789-codex-0.170.0"]}]}"#;
    let found = installed(array);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].element, "codex");
    assert_eq!(found[0].version.as_deref(), Some("0.170.0"));
    assert!(installed("not json").is_empty());

    // An output of the package (`-man`) is not its version: the plain output wins.
    let outputs = r#"{"elements":{"codex":{"storePaths":[
        "/nix/store/abcdfghijklmnpqrsvwxyz0123456789-codex-0.171.0-man",
        "/nix/store/abcdfghijklmnpqrsvwxyz0123456789-codex-0.171.0"]}}}"#;

    assert_eq!(installed(outputs)[0].version.as_deref(), Some("0.171.0"));

    let only_output = r#"{"elements":{"codex":{"storePaths":[
        "/nix/store/abcdfghijklmnpqrsvwxyz0123456789-codex-0.171.0-doc"]}}}"#;

    assert_eq!(installed(only_output)[0].version, None);
    assert!(installed("{}").is_empty());
}

#[test]
fn an_engine_request_and_its_replies_round_trip() {
    let request = engine("codex", EngineAction::Update);
    let line = request.to_line();

    assert!(line.contains(r#""op":"engine""#) && line.contains(r#""action":"update""#));
    assert_eq!(dune_launcher::protocol::decode_request(&line), Ok(request));
    assert!(matches!(
        dune_launcher::protocol::decode_request(
            r#"{"v":1,"op":"engine","engine":"codex","action":"purge"}"#
        ),
        Err(Reply::Error {
            error: ErrorCode::BadRequest,
            ..
        })
    ));
    assert_eq!(Reply::decode(&Reply::Done.to_line()), Ok(Reply::Done));
}
