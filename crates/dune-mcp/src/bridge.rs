//! The connection from `dune mcp` to the daemon, over a token-checked Unix socket.

use std::io::{BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use dune_launcher::envs::BUILD_LIMIT;
use serde_json::{Value, json};

use crate::McpError;
use crate::lines::{Line, read_line};

/// The longest line either side may send.
const LINE_MAX: usize = 1024 * 1024;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// The longest a tool call waits for the daemon: a package set build (`env_build`) takes up to
/// the launcher's `BUILD_LIMIT`, and the bridge must never give up before the daemon answers.
const CALL_TIMEOUT: Duration = Duration::from_secs(BUILD_LIMIT.as_secs() + 5 * 60);

pub struct Bridge {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    next_id: u64,
    /// Set once a call failed in transit: the stream may hold a late answer.
    lost: bool,
}

impl Bridge {
    /// Connects and presents the token. A refused token is an error carrying the daemon's reason.
    pub fn connect(socket: &Path, token: &str) -> Result<Self, McpError> {
        let stream = UnixStream::connect(socket)?;
        let writer = stream.try_clone()?;
        let mut bridge = Self {
            reader: BufReader::new(stream),
            writer,
            next_id: 1,
            lost: false,
        };

        bridge.set_call_timeout(HANDSHAKE_TIMEOUT);
        bridge.send(&json!({"v": 1, "token": token}))?;
        let hello = bridge.receive().map_err(McpError::Bridge)?;

        bridge.set_call_timeout(CALL_TIMEOUT);

        if hello["ok"].as_bool() == Some(true) {
            return Ok(bridge);
        }

        let code = hello["error"].as_str().unwrap_or("refused");
        let message = hello["message"]
            .as_str()
            .unwrap_or("the daemon refused the token");

        Err(McpError::Bridge(format!("{code}: {message}")))
    }

    /// How long a call waits for the daemon before it gives up.
    pub fn set_call_timeout(&mut self, timeout: Duration) {
        // A zero duration is refused by the socket; a failure only leaves the old timeout.
        let _ = self.writer.set_read_timeout(Some(timeout));
    }

    /// Calls a daemon-side tool. `Err` is the tool's error text.
    pub fn call(&mut self, tool: &str, args: Value) -> Result<String, String> {
        if self.lost {
            return Err("bridge: the connection was lost after an earlier failure".to_owned());
        }

        let id = self.next_id;

        self.next_id += 1;
        let reply = self
            .send(&json!({"id": id, "tool": tool, "args": args}))
            .map_err(|err| format!("bridge: {err}"))
            .and_then(|()| self.receive());

        let reply = reply.inspect_err(|_| self.lost = true)?;

        if reply["id"].as_u64() != Some(id) {
            self.lost = true;

            return Err("bridge: the daemon answered another request".to_owned());
        }

        let text = reply["text"].as_str().unwrap_or_default().to_owned();

        if reply["ok"].as_bool() == Some(true) {
            Ok(text)
        } else {
            Err(text)
        }
    }

    fn send(&mut self, message: &Value) -> Result<(), McpError> {
        writeln!(self.writer, "{message}")?;
        self.writer.flush()?;

        Ok(())
    }

    fn receive(&mut self) -> Result<Value, String> {
        let bytes = match read_line(&mut self.reader, LINE_MAX) {
            Ok(Line::Text(bytes)) => bytes,
            Ok(Line::Eof) => return Err("bridge: the daemon closed the connection".to_owned()),
            Ok(Line::TooLong) => return Err("bridge: the daemon sent a line over 1 MiB".to_owned()),
            Err(err) if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Err("bridge: timed out waiting for the daemon".to_owned());
            }
            Err(err) => return Err(format!("bridge: {err}")),
        };

        serde_json::from_slice(&bytes).map_err(|err| format!("bridge: unreadable answer: {err}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_outlasts_a_package_set_build() {
        assert!(CALL_TIMEOUT > BUILD_LIMIT);
        assert_eq!(CALL_TIMEOUT, Duration::from_secs(35 * 60));
    }
}
