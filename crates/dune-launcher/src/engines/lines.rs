//! The progress of a nix command: its stderr, split into lines.

use std::collections::VecDeque;
use std::time::Duration;

use tokio::process::ChildStderr;
use tokio::sync::mpsc;

use crate::tail::for_each_chunk;

/// The longest progress line, in characters.
const LINE_CHARS: usize = 500;
/// The bytes kept of one line before it is cut to [`LINE_CHARS`] (four bytes a character).
const LINE_BYTES: usize = LINE_CHARS * 4;
/// How many of the last lines a failure message can use.
const TAIL_LINES: usize = 8;

/// One progress line, and how many lines were dropped before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub line: String,
    pub skipped: u32,
}

/// How long [`ProgressSink::finish`] waits for room in the queue.
const FINISH_WAIT: Duration = Duration::from_secs(1);

/// Sends progress lines without waiting: a full queue drops the line, and the count of dropped
/// lines rides on the next line that gets through. The last dropped line is kept, so that
/// [`ProgressSink::finish`] can send it at the end with the count of the others.
#[derive(Debug)]
pub struct ProgressSink {
    tx: mpsc::Sender<Progress>,
    dropped: u32,
    held: Option<String>,
}

impl ProgressSink {
    pub fn new(tx: mpsc::Sender<Progress>) -> Self {
        Self {
            tx,
            dropped: 0,
            held: None,
        }
    }

    /// Sends `line`, which already carries `skipped` dropped lines of an earlier hop.
    pub fn send(&mut self, line: String, skipped: u32) {
        let skipped = self.dropped.saturating_add(skipped);

        match self.tx.try_send(Progress {
            line: line.clone(),
            skipped,
        }) {
            Ok(()) => {
                self.dropped = 0;
                self.held = None;
            }
            Err(_) => {
                self.dropped = skipped.saturating_add(1);
                self.held = Some(line);
            }
        }
    }

    /// The stream ended: sends the last dropped line, if any, carrying the count of the lines
    /// dropped before it. It waits up to a second for room, then gives up.
    pub async fn finish(&mut self) {
        let Some(line) = self.held.take() else {
            return;
        };
        let skipped = self.dropped.saturating_sub(1);

        self.dropped = 0;

        let _ = self
            .tx
            .send_timeout(Progress { line, skipped }, FINISH_WAIT)
            .await;
    }
}

/// Reads `stderr` to its end: each line goes to `sink`, and the last few are returned for a
/// failure message.
pub(super) async fn pump(stderr: Option<ChildStderr>, sink: &mut ProgressSink) -> Vec<String> {
    let mut lines = LineSplitter::default();
    let mut tail: VecDeque<String> = VecDeque::new();
    let mut keep = |line: String| {
        sink.send(line.clone(), 0);

        tail.push_back(line);

        if tail.len() > TAIL_LINES {
            tail.pop_front();
        }
    };

    for_each_chunk(stderr, |chunk| lines.push(chunk, &mut keep)).await;
    lines.finish(&mut keep);
    sink.finish().await;

    tail.into()
}

/// What a reply message may hold once JSON-escaped, so the whole reply line stays under the
/// client's 4 KiB line cap with room for its other fields.
const ESCAPED_BYTES: usize = 3000;
/// And before escaping.
const RAW_BYTES: usize = 2048;

/// `text` cut to fit a reply: at most [`RAW_BYTES`] bytes, and at most [`ESCAPED_BYTES`] once
/// JSON-escaped (a quote or a backslash takes two bytes, a control character six), on a
/// character boundary. It keeps the start.
pub fn cap_message(text: &str) -> &str {
    let text = cap_bytes(text, RAW_BYTES);
    let mut escaped = 0_usize;

    for (index, c) in text.char_indices() {
        escaped += match c {
            '"' | '\\' => 2,
            c if c.is_control() => 6,
            c => c.len_utf8(),
        };

        if escaped > ESCAPED_BYTES {
            return text.get(..index).unwrap_or_default();
        }
    }

    text
}

/// The first `max` bytes of `text`, cut on a character boundary.
fn cap_bytes(text: &str, max: usize) -> &str {
    let mut end = max.min(text.len());

    while !text.is_char_boundary(end) {
        end -= 1;
    }

    text.get(..end).unwrap_or_default()
}

/// The last `max` bytes of `text`, cut on a character boundary.
pub(super) fn tail_bytes(text: &str, max: usize) -> &str {
    let mut start = text.len().saturating_sub(max);

    while !text.is_char_boundary(start) {
        start += 1;
    }

    text.get(start..).unwrap_or_default()
}

/// Splits a byte stream into lines at `\n` or `\r`, keeping at most [`LINE_BYTES`] of a line and
/// dropping control characters but the tab, and cutting each to [`LINE_CHARS`] characters.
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
        // Control characters (a colour escape, say) go: they would swell a JSON line sixfold.
        let text: String = String::from_utf8_lossy(&self.line)
            .chars()
            .filter(|c| !c.is_control() || *c == '\t')
            .collect();

        self.line.clear();

        let text = text.trim();

        if !text.is_empty() {
            emit(text.chars().take(LINE_CHARS).collect());
        }
    }
}
