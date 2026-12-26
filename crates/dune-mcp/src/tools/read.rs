//! `read_range`: numbered lines of a file, read by streaming.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use super::capped::cut;
use crate::{LINE_CHARS, READ_DEFAULT, READ_MAX, open_beneath};

/// How much of the start of a file is checked for a NUL.
const BINARY_PROBE: u64 = 8 * 1024;

#[derive(Deserialize)]
pub struct Args {
    path: String,
    start: Option<usize>,
    end: Option<usize>,
    max_lines: Option<usize>,
}

pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": {"type": "string", "description": "File, relative to the work dir"},
            "start": {"type": "integer", "minimum": 1, "description": "First line, 1-based"},
            "end": {"type": "integer", "minimum": 1, "description": "Last line"},
            "max_lines": {"type": "integer", "minimum": 1, "maximum": READ_MAX},
        },
        "required": ["path"],
    })
}

pub fn run(root: &Path, args: &Args) -> Result<String, String> {
    let start = args.start.unwrap_or(1);

    if start == 0 {
        return Err("start is 1-based".to_owned());
    }

    let mut file = open_beneath(root, &args.path)?;
    let kind = file
        .metadata()
        .map_err(|err| format!("{}: {err}", args.path))?
        .file_type();

    if kind.is_dir() {
        return Err(format!("{} is a folder", args.path));
    }

    if !kind.is_file() {
        return Err(format!("{} is not a regular file", args.path));
    }

    if is_binary(&mut file).map_err(|err| format!("{}: {err}", args.path))? {
        return Err(format!("{} is a binary file", args.path));
    }

    let max = args.max_lines.unwrap_or(READ_DEFAULT).clamp(1, READ_MAX);
    let last = args
        .end
        .unwrap_or(usize::MAX)
        .min(start.saturating_add(max - 1));

    let (text, shown, total) =
        lines(file, start, last).map_err(|err| format!("{}: {err}", args.path))?;

    let range = match shown {
        0 => "0-0".to_owned(),
        count => format!("{start}-{}", start + count - 1),
    };

    Ok(format!("{text}[lines {range} of {total}]"))
}

fn is_binary(file: &mut File) -> io::Result<bool> {
    let mut head = Vec::new();

    file.by_ref().take(BINARY_PROBE).read_to_end(&mut head)?;
    file.seek(SeekFrom::Start(0))?;

    Ok(head.contains(&0))
}

/// The numbered lines `start..=last`, how many there are, and the total lines in the file.
fn lines(file: File, start: usize, last: usize) -> io::Result<(String, usize, usize)> {
    let mut reader = BufReader::new(file);
    let mut text = String::new();
    let mut buffer = Vec::new();
    let mut number = 0_usize;
    let mut shown = 0_usize;

    loop {
        let wanted = (start..=last).contains(&(number + 1));

        buffer.clear();

        if !read_line(
            &mut reader,
            &mut buffer,
            if wanted { LINE_CHARS * 4 + 4 } else { 0 },
        )? {
            return Ok((text, shown, number));
        }

        number += 1;

        if wanted {
            let line = String::from_utf8_lossy(&buffer);

            text.push_str(&format!("{number}\t{}\n", cut(line.trim_end_matches('\r'))));
            shown += 1;
        }
    }
}

/// Reads one line, keeping at most `keep` bytes of it and discarding the rest.
/// Returns false at the end of the file.
fn read_line(reader: &mut impl BufRead, into: &mut Vec<u8>, keep: usize) -> io::Result<bool> {
    let mut any = false;

    loop {
        let chunk = reader.fill_buf()?;

        if chunk.is_empty() {
            return Ok(any);
        }

        any = true;
        let newline = chunk.iter().position(|&byte| byte == b'\n');
        let line_end = newline.unwrap_or(chunk.len());
        let room = keep.saturating_sub(into.len());

        into.extend_from_slice(&chunk[..line_end.min(room)]);
        let used = newline.map_or(chunk.len(), |at| at + 1);

        reader.consume(used);

        if newline.is_some() {
            return Ok(true);
        }
    }
}
