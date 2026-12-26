//! The progress of a nix command: its stderr, split into lines.

use std::collections::VecDeque;

use tokio::process::ChildStderr;
use tokio::sync::mpsc;

use crate::tail::for_each_chunk;

/// The longest progress line, in characters.
const LINE_CHARS: usize = 500;
/// The bytes kept of one line before it is cut to [`LINE_CHARS`] (four bytes a character).
const LINE_BYTES: usize = LINE_CHARS * 4;
/// How many of the last lines a failure message can use.
const TAIL_LINES: usize = 8;

/// Reads `stderr` to its end: each line goes to `progress` (a full queue drops it), and the last
/// few are returned for a failure message.
pub(super) async fn pump(
    stderr: Option<ChildStderr>,
    progress: &mpsc::Sender<String>,
) -> Vec<String> {
    let mut lines = LineSplitter::default();
    let mut tail: VecDeque<String> = VecDeque::new();
    let mut keep = |line: String| {
        let _ = progress.try_send(line.clone());

        tail.push_back(line);

        if tail.len() > TAIL_LINES {
            tail.pop_front();
        }
    };

    for_each_chunk(stderr, |chunk| lines.push(chunk, &mut keep)).await;
    lines.finish(&mut keep);

    tail.into()
}

/// Splits a byte stream into lines at `\n` or `\r`, keeping at most [`LINE_BYTES`] of a line and
/// cutting each to [`LINE_CHARS`] characters.
#[derive(Default)]
struct LineSplitter {
    line: Vec<u8>,
}

impl LineSplitter {
    fn push(&mut self, chunk: &[u8], emit: &mut impl FnMut(String)) {
        for &byte in chunk {
            if matches!(byte, b'\n' | b'\r') {
                self.finish(emit);
            } else if self.line.len() < LINE_BYTES {
                self.line.push(byte);
            }
        }
    }

    fn finish(&mut self, emit: &mut impl FnMut(String)) {
        let text = String::from_utf8_lossy(&self.line).into_owned();

        self.line.clear();

        let text = text.trim();

        if !text.is_empty() {
            emit(text.chars().take(LINE_CHARS).collect());
        }
    }
}
