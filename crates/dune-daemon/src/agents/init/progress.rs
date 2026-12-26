//! The coordinator's `.dune/init-progress.md`: which specialists it chose.

use std::path::Path;

use dune_launcher::read_small;

use super::specialists::{Pick, default_picks, parse_specialists};

/// The longest progress file read.
const PROGRESS_CAP: usize = 256 << 10;

/// The specialists to start, and what the owner should know about how they were chosen.
pub(super) struct Planned {
    pub picks: Vec<Pick>,
    pub notes: Vec<String>,
}

fn fallback(why: &str) -> Planned {
    Planned {
        picks: default_picks(),
        notes: vec![format!("{why}; using the default list")],
    }
}

/// Reads the list from the progress file in `workdir`. The file is opened without following a
/// symlink or blocking, must be a regular file, and is read up to 256 KiB; a missing, unreadable
/// or oversized file, or one without the section, gives the default list and a note.
pub(super) async fn plan(workdir: Option<String>) -> Planned {
    let Some(workdir) = workdir else {
        return fallback("the coordinator has no worktree");
    };

    let read = tokio::task::spawn_blocking(move || {
        read_small(
            Path::new(&workdir),
            &[".dune"],
            "init-progress.md",
            PROGRESS_CAP,
        )
    })
    .await;

    match read {
        Ok(Ok(Some(text))) => match parse_specialists(&text) {
            Some(parsed) => Planned {
                picks: parsed.roles,
                notes: parsed.notes,
            },
            None => fallback("`.dune/init-progress.md` has no `## Specialists` section"),
        },
        Ok(Ok(None)) => fallback("the coordinator left no `.dune/init-progress.md`"),
        Ok(Err(error)) => fallback(&format!("cannot read `.dune/init-progress.md` ({error})")),
        Err(error) => fallback(&format!("cannot read `.dune/init-progress.md` ({error})")),
    }
}
