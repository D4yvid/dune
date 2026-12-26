//! Repo-configured programs that leave a marker when they run, for the guard tests.

use std::path::Path;

use dune_launcher::Context;

use super::repo::{git, repo};

/// The driver commands each planted name gets.
const KEYS: [(&str, &str); 5] = [
    ("filter", "smudge"),
    ("filter", "clean"),
    ("filter", "process"),
    ("diff", "textconv"),
    ("merge", "driver"),
];

/// Configures the drivers `evil` (named by the tree's `.gitattributes`) and `inner` (named by
/// `.git/info/attributes`) to leave markers in `dir` when they run.
pub fn plant_drivers(ctx: &Context, dir: &Path) {
    let project = repo(ctx);

    for name in ["evil", "inner"] {
        let run = |what: &str| format!("sh -c 'touch {}/{name}-{what}.ran; cat'", dir.display());

        for (section, key) in KEYS {
            git(
                &project,
                &["config", &format!("{section}.{name}.{key}"), &run(key)],
            );
        }

        git(
            &project,
            &["config", &format!("filter.{name}.required"), "true"],
        );
    }

    std::fs::write(
        project.join(".git/info/attributes"),
        "*.txt filter=inner merge=inner diff=inner\n",
    )
    .unwrap();
}

/// The host's git with both drivers turned off, for the test's own commits.
pub fn quiet(dir: &Path, args: &[&str]) {
    let mut all: Vec<String> = Vec::new();

    for name in ["evil", "inner", "lfs"] {
        for (section, key) in KEYS {
            all.extend(["-c".to_owned(), format!("{section}.{name}.{key}=")]);
        }

        all.extend(["-c".to_owned(), format!("filter.{name}.required=false")]);
    }

    all.extend(args.iter().map(|arg| (*arg).to_owned()));
    git(dir, &all.iter().map(String::as_str).collect::<Vec<_>>());
}

/// The markers of the programs that ran.
pub fn ran(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".ran"))
        .collect()
}
