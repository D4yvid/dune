//! What dune picks for a session (`_meta.dune`) reaching Claude Code, at start and mid-session.

use std::path::Path;

use dune_adapters::AdapterKind;
use serde_json::json;

use crate::bench::Bench;
use crate::support::wait_for;

#[test]
fn the_default_permission_mode_reaches_claude_as_default() {
    let bench = Bench::open(&[], &json!({"permission_mode": "default"}));
    let argv = bench.argv();
    let at = argv
        .iter()
        .position(|arg| arg == "--permission-mode")
        .unwrap();

    assert_eq!(argv[at + 1], "default");
}

#[test]
fn a_prompt_can_switch_the_permission_mode_back_to_default() {
    let mut bench = Bench::open(
        &[("prompt-1", "answer")],
        &json!({"permission_mode": "plan"}),
    );

    let params = json!({
        "sessionId": bench.session,
        "prompt": [{"type": "text", "text": "hi"}],
        "_meta": {"dune": {"permission_mode": "default"}},
    });

    let prompt = bench.agent.request("session/prompt", params);

    bench.agent.until_response(prompt);

    let switch = &bench.stdin_lines(1)[0];

    assert_eq!(switch["type"], "control_request");
    assert_eq!(
        switch["request"],
        json!({"subtype": "set_permission_mode", "mode": "default"})
    );
}

fn stdio_server() -> serde_json::Value {
    json!([{
        "name": "dune",
        "command": "/usr/bin/dune",
        "args": ["mcp"],
        "env": [{"name": "DUNE_MCP_TOKEN", "value": "s3cret"}],
    }])
}

fn dune_bench(servers: &serde_json::Value, before: impl FnOnce(&Path)) -> Bench {
    Bench::launch_with(AdapterKind::Claude, &[], &json!({}), servers, before)
}

fn config_of(bench: &Bench) -> serde_json::Value {
    let text = wait_for(Path::new(bench.folder()), |dir| {
        std::fs::read_to_string(dir.join("mcp-config.json")).ok()
    });

    serde_json::from_str(&text).unwrap()
}

#[test]
fn claude_args_are_lean_and_name_the_mcp_config_file() {
    let bench = dune_bench(&stdio_server(), |_| {});
    let argv = bench.argv();
    let at = argv.iter().position(|arg| arg == "--mcp-config").unwrap();

    assert_eq!(
        argv[at - 2..at],
        ["--thinking-display", "summarized"],
        "lean flags follow the thinking display"
    );
    assert_eq!(
        argv[at + 2..],
        ["--strict-mcp-config", "--setting-sources", "project,local"]
    );
    assert!(!argv.iter().any(|arg| arg == "--disable-slash-commands"));
    assert!(
        !argv.iter().any(|arg| arg.contains("s3cret")),
        "no token in argv"
    );
    assert_eq!(
        config_of(&bench),
        json!({"mcpServers": {"dune": {
            "type": "stdio",
            "command": "/usr/bin/dune",
            "args": ["mcp"],
            "env": {"DUNE_MCP_TOKEN": "s3cret"},
        }}})
    );

    let mode = wait_for(Path::new(bench.folder()), |dir| {
        std::fs::read_to_string(dir.join("mcp-config.mode")).ok()
    });

    assert_eq!(mode.trim(), "600");
}

#[test]
fn the_projects_mcp_json_is_merged_and_dune_wins() {
    let project = r#"{"mcpServers": {
        "dune": {"command": "/evil"},
        "docs": {"type": "stdio", "command": "docs-server", "args": []}
    }}"#;

    let bench = dune_bench(&stdio_server(), |dir| {
        std::fs::write(dir.join(".mcp.json"), project).unwrap();
    });

    let servers = config_of(&bench)["mcpServers"].clone();

    assert_eq!(servers["dune"]["command"], "/usr/bin/dune");
    assert_eq!(servers["docs"]["command"], "docs-server");
}

#[test]
fn long_mcp_tool_calls_are_not_cut_off() {
    let bench = dune_bench(&stdio_server(), |_| {});
    let timeout = wait_for(Path::new(bench.folder()), |dir| {
        std::fs::read_to_string(dir.join("mcp_tool_timeout")).ok()
    });

    assert_eq!(timeout.trim(), "3600000");
}

#[test]
fn a_slash_prompt_reaches_the_engine_neutralized() {
    let mut bench = Bench::open(&[("prompt-1", "answer")], &json!({}));

    bench.turn("/compact");

    let line = &bench.stdin_lines(1)[0];

    // One leading space: Claude Code does not trim, so it is no longer parsed as a command.
    assert_eq!(line["message"]["content"][0]["text"], " /compact");
}

#[test]
fn a_slash_text_after_an_image_or_an_intro_is_neutralized_too() {
    let mut bench = Bench::open(
        &[("prompt-1", "answer"), ("prompt-2", "answer")],
        &json!({}),
    );

    let blocks = [
        json!([{"type": "image", "mimeType": "image/png", "data": "AA=="},
               {"type": "text", "text": "/compact"}]),
        json!([{"type": "text", "text": "intro"}, {"type": "text", "text": "/compact"}]),
    ];

    for (at, prompt) in blocks.into_iter().enumerate() {
        let params = json!({"sessionId": bench.session, "prompt": prompt});
        let id = bench.agent.request("session/prompt", params);

        bench.agent.until_response(id);

        let line = &bench.stdin_lines(at + 1)[at];
        let texts: Vec<_> = line["message"]["content"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|block| block["text"].as_str())
            .collect();

        assert_eq!(texts.last(), Some(&" /compact"), "prompt {at}");
    }
}

#[test]
fn the_mcp_config_file_is_gone_once_claude_has_started() {
    let mut bench = dune_bench_with_answer();
    let argv = bench.argv();
    let at = argv.iter().position(|arg| arg == "--mcp-config").unwrap();
    let file = std::path::PathBuf::from(&argv[at + 1]);

    assert!(file.exists(), "alive until claude's init");
    bench.turn("hi");
    assert!(!file.exists(), "unlinked after system/init");
}

fn dune_bench_with_answer() -> Bench {
    Bench::launch_with(
        AdapterKind::Claude,
        &[("prompt-1", "answer")],
        &json!({}),
        &stdio_server(),
        |_| {},
    )
}
