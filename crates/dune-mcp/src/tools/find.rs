//! `find_files`: paths by glob, sorted, bounded.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use super::capped::Capped;
use super::walk::{PathGlob, files, scope};
use crate::{FIND_BYTES, FIND_DEFAULT, FIND_MAX};

#[derive(Deserialize)]
pub struct Args {
    pattern: String,
    path: Option<String>,
    max_results: Option<usize>,
}

pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "pattern": {"type": "string", "description": "Glob, such as *.rs or src/**/mod.rs"},
            "path": {"type": "string", "description": "Folder to look in, relative to the work dir"},
            "max_results": {"type": "integer", "minimum": 1, "maximum": FIND_MAX},
        },
        "required": ["pattern"],
    })
}

pub fn run(root: &Path, args: &Args) -> Result<String, String> {
    let (real_root, start) = scope(root, args.path.as_deref())?;
    let glob = PathGlob::new(&args.pattern)?;
    let max = args.max_results.unwrap_or(FIND_DEFAULT).clamp(1, FIND_MAX);
    let mut out = Capped::new(max, FIND_BYTES);

    files(&real_root, &start, Some(&glob), |_, relative| {
        out.item(relative)
    });

    Ok(if out.is_empty() {
        "no files".to_owned()
    } else {
        out.finish("files")
    })
}
