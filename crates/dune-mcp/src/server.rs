//! The stdio loop: one JSON-RPC message per line.

use std::io::{BufRead, Write};

use crate::lines::{Line, read_line};
use crate::protocol::{PARSE_ERROR, error, handle_line};
use crate::{McpError, ToolContext};

/// The longest request line accepted.
const LINE_MAX: usize = 1024 * 1024;

/// Serves requests from `input` until it ends, writing one answer line per request.
pub fn serve(
    mut input: impl BufRead,
    mut output: impl Write,
    mut ctx: ToolContext,
) -> Result<(), McpError> {
    loop {
        let answer = match read_line(&mut input, LINE_MAX)? {
            Line::Eof => return Ok(()),
            Line::TooLong => Some(error(
                &serde_json::Value::Null,
                PARSE_ERROR,
                "line too long",
            )),
            Line::Text(bytes) => match String::from_utf8(bytes) {
                Ok(line) if line.trim().is_empty() => None,
                Ok(line) => handle_line(&line, &mut ctx),
                Err(_) => Some(error(&serde_json::Value::Null, PARSE_ERROR, "not UTF-8")),
            },
        };

        if let Some(answer) = answer {
            writeln!(output, "{answer}")?;
            output.flush()?;
        }
    }
}
