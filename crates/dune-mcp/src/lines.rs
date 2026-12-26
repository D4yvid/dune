//! Reading a line with a ceiling on its size.

use std::io::{self, BufRead};

pub enum Line {
    Eof,
    Text(Vec<u8>),
    /// The line was over the ceiling; the rest of it has been skipped.
    TooLong,
}

/// Reads one line without its newline, keeping at most `cap` bytes in memory.
pub fn read_line(reader: &mut impl BufRead, cap: usize) -> io::Result<Line> {
    let mut line = Vec::new();
    let mut too_long = false;
    let mut any = false;

    loop {
        let chunk = reader.fill_buf()?;

        if chunk.is_empty() {
            break;
        }

        any = true;
        let newline = chunk.iter().position(|&byte| byte == b'\n');
        let end = newline.unwrap_or(chunk.len());
        let used = newline.map_or(chunk.len(), |at| at + 1);

        if !too_long {
            if line.len() + end > cap {
                too_long = true;
                line.clear();
            } else {
                line.extend_from_slice(&chunk[..end]);
            }
        }

        reader.consume(used);

        if newline.is_some() {
            break;
        }
    }

    Ok(match (any, too_long) {
        (false, _) => Line::Eof,
        (true, true) => Line::TooLong,
        (true, false) => Line::Text(line),
    })
}
