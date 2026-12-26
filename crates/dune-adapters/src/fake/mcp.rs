//! The fake's MCP words: echo the servers it got, or call a tool on the first one.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;

use serde_json::{Value, json};

use super::{Inner, end_turn};
use crate::Done;

impl Inner {
    /// One `"mcp: <name> <command> <args>"` message per server.
    pub(super) fn mcp_servers(&self, done: Done) {
        for server in &self.mcp {
            self.chunk(&format!(
                "mcp: {} {} {}",
                server.name,
                server.command,
                server.args.join(" ")
            ));
        }

        end_turn(done);
    }

    /// One `"mcp-env: <name>=<value>"` message per env entry of the first server.
    pub(super) fn mcp_env(&self, done: Done) {
        for (name, value) in self.mcp.first().map_or(&[][..], |server| &server.env[..]) {
            self.chunk(&format!("mcp-env: {name}={value}"));
        }

        end_turn(done);
    }

    /// Calls `tool` on the first server on its own thread, then ends the turn.
    pub(super) fn mcp_call(this: &Arc<Self>, tool: String, args: String, done: Done) {
        let inner = Arc::clone(this);

        // The thread owns `done`; a failed spawn is the one case it is lost, and the turn then
        // never ends, which a test sees at once.
        let spawned = std::thread::Builder::new()
            .name("dune-fake-mcp".to_owned())
            .spawn(move || {
                let text = match inner.call_first(&tool, &args) {
                    Ok(text) => format!("mcp: {text}"),
                    Err(reason) => format!("mcp error: {reason}"),
                };

                inner.chunk(&text);
                end_turn(done);
            });

        if let Err(error) = spawned {
            tracing::error!(%error, "the fake could not start its MCP thread");
        }
    }

    fn call_first(&self, tool: &str, args: &str) -> Result<String, String> {
        let server = self.mcp.first().ok_or("no MCP server")?;
        let args: Value = serde_json::from_str(args).map_err(|error| error.to_string())?;
        let mut child = Command::new(&server.command)
            .args(&server.args)
            .envs(server.env.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| error.to_string())?;

        let result = round_trip(&mut child, tool, &args);

        child.kill().ok();
        child.wait().ok();

        result
    }
}

fn round_trip(child: &mut Child, tool: &str, args: &Value) -> Result<String, String> {
    let stdin = child.stdin.as_mut().ok_or("no stdin")?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let mut lines = BufReader::new(stdout);

    send(
        stdin,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "dune-fake", "version": "0"},
        }}),
    )?;
    reply(&mut lines, 1)?;
    send(
        stdin,
        &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    )?;
    send(
        stdin,
        &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": tool, "arguments": args}}),
    )?;

    let result = reply(&mut lines, 2)?;
    let text = result["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned();

    if result["result"]["isError"] == true {
        return Err(text);
    }

    Ok(text)
}

fn send(stdin: &mut ChildStdin, message: &Value) -> Result<(), String> {
    writeln!(stdin, "{message}").map_err(|error| error.to_string())
}

/// The response to request `id`; other lines are skipped.
fn reply(lines: &mut BufReader<ChildStdout>, id: u64) -> Result<Value, String> {
    let mut line = String::new();

    loop {
        line.clear();

        if lines
            .read_line(&mut line)
            .map_err(|error| error.to_string())?
            == 0
        {
            return Err("the MCP server closed its output".to_owned());
        }

        let Ok(message) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };

        if message["id"] == id {
            if let Some(error) = message.get("error") {
                return Err(error.to_string());
            }

            return Ok(message);
        }
    }
}
