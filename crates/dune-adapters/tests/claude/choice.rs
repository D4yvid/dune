//! What dune picks for a session (`_meta.dune`) reaching Claude Code, at start and mid-session.

use serde_json::json;

use crate::bench::Bench;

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
