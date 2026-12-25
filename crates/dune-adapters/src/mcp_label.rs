// Adapted from moe (crates/moe-adapters/src/lib.rs), AGPL-3.0-only.
//! The title of an MCP tool call: `server: tool`, humanized.

/// `server: tool`, with the server's own title (`display`) when it says more than the wire name.
pub(crate) fn mcp_label(server: &str, tool: &str, display: Option<&str>) -> String {
    let squash = |text: &str| {
        text.chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase()
    };

    let display = display
        .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|text| !text.is_empty() && squash(text) != squash(tool));

    let name = display.unwrap_or_else(|| humanize(tool));
    let words: Vec<&str> = server.split('_').filter(|word| !word.is_empty()).collect();
    let prefix = format!("{}: ", words.join(" "));

    // A title that already starts with the server does not repeat it.
    let repeats = name.len() > prefix.len()
        && name
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(&prefix));

    if repeats {
        return format!("{prefix}{}", &name[prefix.len()..]);
    }

    prefix + &name
}

/// Splits on `_ . - : space` (or camelCase when there are none) and lower-cases every word but
/// those with inner capitals ("GitHub").
fn humanize(tool: &str) -> String {
    const SEPARATORS: [char; 5] = ['_', '.', '-', ':', ' '];

    let text = if tool.chars().any(char::is_lowercase) {
        tool.to_owned()
    } else {
        tool.to_lowercase()
    };

    let text = if text.contains(SEPARATORS) {
        text
    } else {
        split_camel(&text)
    };

    let words: Vec<String> = text
        .split(SEPARATORS)
        .filter(|word| !word.is_empty())
        .map(|word| {
            if word.chars().skip(1).any(char::is_uppercase) {
                word.to_owned()
            } else {
                word.to_lowercase()
            }
        })
        .collect();

    if words.is_empty() {
        tool.to_owned()
    } else {
        words.join(" ")
    }
}

/// `getIssue` → `get Issue`.
fn split_camel(text: &str) -> String {
    let mut out = String::new();
    let mut lower_before = false;

    for c in text.chars() {
        if c.is_uppercase() && lower_before {
            out.push(' ');
        }

        lower_before = c.is_lowercase() || c.is_ascii_digit();
        out.push(c);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_labels() {
        assert_eq!(
            mcp_label("backboard", "list_tasks", None),
            "backboard: list tasks"
        );
        assert_eq!(
            mcp_label("claude_ai_Linear", "list_issues", None),
            "claude ai Linear: list issues"
        );
        assert_eq!(
            mcp_label("gh", "search_GitHub_repos", None),
            "gh: search GitHub repos"
        );
        assert_eq!(mcp_label("x", "getIssue", None), "x: get issue");
        assert_eq!(mcp_label("x", "LIST_ALL", None), "x: list all");
        assert_eq!(
            mcp_label("backboard", "list_tasks", Some("List tasks")),
            "backboard: list tasks"
        );
        assert_eq!(
            mcp_label("backboard", "add_task", Some("Add a  task\n")),
            "backboard: Add a task"
        );
        assert_eq!(
            mcp_label("backboard", "add_task", Some("Backboard: Create task")),
            "backboard: Create task"
        );
        assert_eq!(
            mcp_label("backboard", "add_task", Some("  ")),
            "backboard: add task"
        );
    }
}
