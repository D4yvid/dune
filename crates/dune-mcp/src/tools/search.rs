//! `search`: a bounded, structured regex search.

use std::io;
use std::path::Path;

use grep_regex::RegexMatcherBuilder;
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder, Sink, SinkContext, SinkMatch};
use serde::Deserialize;
use serde_json::{Value, json};

use super::capped::{Capped, cut};
use super::walk::{PathGlob, files, scope};
use crate::{CONTEXT_MAX, SEARCH_BYTES, SEARCH_DEFAULT, SEARCH_MAX};

/// A single line is held in memory while it is searched; longer ones are skipped.
const LINE_HEAP: usize = 8 * 1024 * 1024;

#[derive(Deserialize)]
pub struct Args {
    pattern: String,
    path: Option<String>,
    glob: Option<String>,
    #[serde(default)]
    fixed: bool,
    #[serde(default)]
    ignore_case: bool,
    context: Option<usize>,
    max_results: Option<usize>,
}

pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "pattern": {"type": "string", "description": "Regex (Rust syntax), or a literal with fixed"},
            "path": {"type": "string", "description": "File or folder, relative to the work dir"},
            "glob": {"type": "string", "description": "Only files matching it, such as *.rs"},
            "fixed": {"type": "boolean", "description": "Treat the pattern as a literal string"},
            "ignore_case": {"type": "boolean"},
            "context": {"type": "integer", "minimum": 0, "maximum": CONTEXT_MAX},
            "max_results": {"type": "integer", "minimum": 1, "maximum": SEARCH_MAX},
        },
        "required": ["pattern"],
    })
}

pub fn run(root: &Path, args: &Args) -> Result<String, String> {
    let (real_root, start) = scope(root, args.path.as_deref())?;
    let glob = args.glob.as_deref().map(PathGlob::new).transpose()?;
    let matcher = RegexMatcherBuilder::new()
        .case_insensitive(args.ignore_case)
        .fixed_strings(args.fixed)
        .build(&args.pattern)
        .map_err(|err| format!("bad regex: {err}"))?;

    let context = args.context.unwrap_or(0).min(CONTEXT_MAX);
    let mut searcher = SearcherBuilder::new()
        .line_number(true)
        .before_context(context)
        .after_context(context)
        .binary_detection(BinaryDetection::quit(0))
        .heap_limit(Some(LINE_HEAP))
        .build();

    let max = args
        .max_results
        .unwrap_or(SEARCH_DEFAULT)
        .clamp(1, SEARCH_MAX);

    let mut out = Capped::new(max, SEARCH_BYTES);

    let mut too_long = 0_usize;

    files(&real_root, &start, glob.as_ref(), |path, relative| {
        let mut sink = Lines {
            out: &mut out,
            path: relative,
            stop: false,
        };

        // A file that cannot be read is skipped, as ripgrep does; one the line limit stops is counted.
        // grep-searcher gives that error no kind of its own (`ErrorKind::Other`), so this depends on
        // its wording "configured allocation limit (..) exceeded"; the test
        // `files_skipped_for_a_line_over_the_heap_limit_are_counted_in_the_note` fails if it changes.
        if let Err(err) = searcher.search_path(&matcher, path, &mut sink) {
            too_long += usize::from(err.to_string().contains("allocation limit"));
        }

        !sink.stop
    });
    let answer = if out.is_empty() {
        "no matches".to_owned()
    } else {
        out.finish("matches")
    };

    Ok(match too_long {
        0 => answer,
        1 => format!("{answer}\n[1 file skipped: a line over 8 MiB]"),
        count => format!("{answer}\n[{count} files skipped: a line over 8 MiB]"),
    })
}

struct Lines<'a> {
    out: &'a mut Capped,
    path: &'a str,
    stop: bool,
}

impl Lines<'_> {
    fn line(&self, separator: char, number: Option<u64>, bytes: &[u8]) -> String {
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim_end_matches(['\n', '\r']);

        format!(
            "{}{separator}{}{separator}{}",
            self.path,
            number.unwrap_or(0),
            cut(text)
        )
    }
}

impl Sink for Lines<'_> {
    type Error = io::Error;

    fn matched(&mut self, _: &Searcher, found: &SinkMatch<'_>) -> Result<bool, io::Error> {
        let line = self.line(':', found.line_number(), found.bytes());

        if self.out.item(&line) {
            return Ok(true);
        }

        self.stop = true;

        Ok(false)
    }

    fn context(&mut self, _: &Searcher, found: &SinkContext<'_>) -> Result<bool, io::Error> {
        self.out
            .extra(&self.line('-', found.line_number(), found.bytes()));

        Ok(true)
    }

    fn context_break(&mut self, _: &Searcher) -> Result<bool, io::Error> {
        self.out.extra("--");

        Ok(true)
    }
}
