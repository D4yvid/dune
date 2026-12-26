//! The role catalog and the `## Specialists` section of `.dune/init-progress.md`.

/// The roles a run may use, in the order their branches merge.
pub const CATALOG: [&str; 5] = ["architect", "designer", "quality", "security", "developer"];

/// The roles a run uses when the coordinator names none.
pub const DEFAULT_ROLES: [&str; 3] = ["architect", "quality", "developer"];

/// The most specialists one run starts.
pub const MAX_SPECIALISTS: usize = 5;

/// A role the coordinator chose, with its reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub role: &'static str,
    pub reason: String,
}

/// The chosen roles in catalog order, and what was dropped on the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub roles: Vec<Pick>,
    pub notes: Vec<String>,
}

/// The default list, each with no reason of its own.
#[must_use]
pub fn default_picks() -> Vec<Pick> {
    DEFAULT_ROLES
        .iter()
        .map(|role| Pick {
            role,
            reason: String::new(),
        })
        .collect()
}

fn catalog_role(name: &str) -> Option<&'static str> {
    let name = name.trim_matches(|c: char| c == '`' || c == '*' || c.is_whitespace());

    CATALOG
        .iter()
        .find(|role| role.eq_ignore_ascii_case(name))
        .copied()
}

/// The lines of the `## Specialists` section: up to the next heading.
fn section(text: &str) -> Option<impl Iterator<Item = &str>> {
    let mut lines = text.lines();

    lines.find(|line| line.trim().eq_ignore_ascii_case("## specialists"))?;

    Some(lines.take_while(|line| !line.trim_start().starts_with('#')))
}

/// Reads the `## Specialists` section, one `- <role>: <reason>` line per specialist. `None`
/// without the section. Roles outside the catalog, repeated ones and those past the limit are
/// dropped, each with a note; a section left with no role gets the default list.
#[must_use]
pub fn parse_specialists(text: &str) -> Option<Parsed> {
    let mut picks: Vec<Pick> = Vec::new();
    let mut notes = Vec::new();

    for line in section(text)? {
        let Some(entry) = line.trim().strip_prefix(['-', '*']) else {
            continue;
        };

        let (name, reason) = entry.split_once(':').unwrap_or((entry, ""));
        let name = name.trim();

        if name.is_empty() {
            continue;
        }

        let Some(role) = catalog_role(name) else {
            notes.push(format!("dropped {name:?}: not a role of the catalog"));

            continue;
        };

        if picks.iter().any(|pick| pick.role == role) {
            notes.push(format!("dropped a repeated {role}"));
        } else if picks.len() >= MAX_SPECIALISTS {
            notes.push(format!(
                "dropped {role}: at most {MAX_SPECIALISTS} specialists"
            ));
        } else {
            picks.push(Pick {
                role,
                reason: reason.trim().to_owned(),
            });
        }
    }

    picks.sort_by_key(|pick| CATALOG.iter().position(|role| *role == pick.role));

    if picks.is_empty() {
        notes.push("the section names no valid role; using the default list".to_owned());
        picks = default_picks();
    }

    Some(Parsed {
        roles: picks,
        notes,
    })
}
