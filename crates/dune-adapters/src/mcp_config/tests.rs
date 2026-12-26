//! Tests of the MCP server config.

use super::*;

#[test]
fn choice_reads_stdio_mcp_servers_and_skips_others() {
    let params = json!({"mcpServers": [
        {"name": "dune", "command": "/bin/dune", "args": ["mcp"],
         "env": [{"name": "A", "value": "1"}, {"name": "bad"}]},
        {"type": "http", "name": "remote", "url": "https://x", "headers": []},
        {"name": "nocommand"},
        {"command": "noname"},
    ]});

    let servers = from_params(&params);

    assert_eq!(
        servers,
        [McpServer {
            name: "dune".to_owned(),
            command: "/bin/dune".to_owned(),
            args: vec!["mcp".to_owned()],
            env: vec![("A".to_owned(), "1".to_owned())],
        }]
    );
    assert!(from_params(&json!({})).is_empty());
}

#[test]
fn debug_never_shows_env_values() {
    let params = json!({"mcpServers": [{"name": "d", "command": "c",
        "env": [{"name": "DUNE_MCP_TOKEN", "value": "s3cret"}]}]});

    let shown = format!("{:?}", from_params(&params));

    assert!(shown.contains("DUNE_MCP_TOKEN"));
    assert!(!shown.contains("s3cret"));
}

fn folder_with(json: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();

    std::fs::write(dir.path().join(".mcp.json"), json).unwrap();

    dir
}

#[test]
fn a_fifo_for_mcp_json_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(dir.path().join(".mcp.json"))
        .status()
        .unwrap();

    assert!(made.success());
    assert!(project_servers(dir.path()).is_empty());
}

#[test]
fn project_entries_without_a_command_or_url_are_dropped() {
    let dir = folder_with(
        r#"{"mcpServers": {"ok": {"command": "x"}, "remote": {"url": "https://x"},
            "str": "nope", "empty": {}, "num": {"command": 1}}}"#,
    );

    let servers = project_servers(dir.path());
    let mut names: Vec<_> = servers.keys().map(String::as_str).collect();

    names.sort_unstable();
    assert_eq!(names, ["ok", "remote"]);
}

#[test]
fn an_mcp_json_over_the_cap_is_ignored() {
    let pad = " ".repeat(usize::try_from(MAX_PROJECT_JSON).unwrap());
    let dir = folder_with(&format!(
        r#"{{"mcpServers": {{"ok": {{"command": "x"}}}}{pad}}}"#
    ));

    assert!(project_servers(dir.path()).is_empty());
}

#[test]
fn a_symlinked_mcp_json_is_refused_without_reading_it() {
    let dir = tempfile::tempdir().unwrap();

    std::os::unix::fs::symlink("/dev/zero", dir.path().join(".mcp.json")).unwrap();

    let started = std::time::Instant::now();

    assert!(project_servers(dir.path()).is_empty());
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}
