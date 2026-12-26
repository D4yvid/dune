//! The stdio loop: one JSON-RPC message per line.

use std::io::{BufRead, Write};

use crate::protocol::handle_line;
use crate::{McpError, ToolContext};

/// Serves requests from `input` until it ends, writing one answer line per request.
pub fn serve(
    input: impl BufRead,
    mut output: impl Write,
    mut ctx: ToolContext,
) -> Result<(), McpError> {
    for line in input.lines() {
        let line = line?;

        if line.trim().is_empty() {
            continue;
        }

        if let Some(answer) = handle_line(&line, &mut ctx) {
            writeln!(output, "{answer}")?;
            output.flush()?;
        }
    }

    Ok(())
}
