//! A bounded answer that counts what it leaves out.

use crate::LINE_CHARS;

/// Left-out items are counted up to this number.
const COUNT_LIMIT: usize = 10_000;

pub struct Capped {
    text: String,
    shown: usize,
    left_out: usize,
    max_items: usize,
    max_bytes: usize,
    full: bool,
}

impl Capped {
    pub fn new(max_items: usize, max_bytes: usize) -> Self {
        Self {
            text: String::new(),
            shown: 0,
            left_out: 0,
            max_items,
            max_bytes,
            full: false,
        }
    }

    /// Adds one counted item. Returns false once counting the rest can stop.
    pub fn item(&mut self, line: &str) -> bool {
        if self.full || self.shown >= self.max_items || !self.fits(line) {
            self.full = true;
            self.left_out += 1;

            return self.left_out < COUNT_LIMIT;
        }

        self.push(line);
        self.shown += 1;

        true
    }

    /// Adds a line that is not counted (context), unless the answer is full.
    pub fn extra(&mut self, line: &str) {
        if !self.full && self.fits(line) {
            self.push(line);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.shown == 0 && self.left_out == 0
    }

    /// The answer, with a note on what was left out (`noun` is `matches` or `files`).
    pub fn finish(mut self, noun: &str) -> String {
        if self.left_out > 0 {
            let count = if self.left_out >= COUNT_LIMIT {
                format!("{COUNT_LIMIT}+")
            } else {
                self.left_out.to_string()
            };

            self.text.push_str(&format!(
                "[{count} more {noun} not shown; narrow the pattern or path]"
            ));
        } else {
            self.text.pop();
        }

        self.text
    }

    fn fits(&self, line: &str) -> bool {
        self.text.len() + line.len() < self.max_bytes
    }

    fn push(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }
}

/// Cuts a line to `LINE_CHARS` characters on a character boundary, with `…` after the cut.
pub fn cut(text: &str) -> String {
    match text.char_indices().nth(LINE_CHARS) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}
