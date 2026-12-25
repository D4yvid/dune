// Adapted from moe (crates/moe-adapters/src/codex.rs and crates/moe-core/src/text.rs),
// AGPL-3.0-only.
//! How a command Codex runs is shown: without its shell wrapper, titled by what it does.

use serde_json::Value;

/// `bash -lc 'cargo test'` → `cargo test`: the command inside a shell wrapper, for display.
pub(super) fn display_command(command: &str) -> String {
    let Some((program, args)) = command.split_once(char::is_whitespace) else {
        return command.to_owned();
    };

    let shell = program
        .trim_matches(['\'', '"'])
        .rsplit('/')
        .next()
        .unwrap_or(program);

    if !matches!(shell, "sh" | "bash" | "zsh" | "fish" | "dash") {
        return command.to_owned();
    }

    let Some(inner) = ["-lc ", "-c ", "-l -c "]
        .iter()
        .find_map(|flag| args.trim_start().strip_prefix(flag))
        .map(str::trim)
    else {
        return command.to_owned();
    };

    let unquoted = ['\'', '"']
        .iter()
        .find_map(|quote| inner.strip_prefix(*quote)?.strip_suffix(*quote));

    unquoted.unwrap_or(inner).to_owned()
}

/// The title and kind of a command: Codex's parsed action for a single read, listing or
/// search, else the command itself.
pub(super) fn command_label(item: &Value, command: &str) -> (String, &'static str) {
    let Some([action]) = item["commandActions"].as_array().map(Vec::as_slice) else {
        return (command.to_owned(), "execute");
    };

    let text = |keys: &[&str], fallback: &str| {
        keys.iter()
            .find_map(|key| action[key].as_str())
            .unwrap_or(fallback)
            .to_owned()
    };

    match action["type"].as_str() {
        Some("read") => (format!("Read {}", text(&["path", "name"], command)), "read"),
        Some("listFiles") => (format!("List {}", text(&["path"], "files")), "search"),
        Some("search") => (
            format!("Search {}", text(&["query", "path"], command)),
            "search",
        ),
        _ => (command.to_owned(), "execute"),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_shell_wrapper_is_stripped() {
        assert_eq!(display_command("/bin/zsh -lc 'echo ok .'"), "echo ok .");
        assert_eq!(
            display_command("/usr/bin/bash -c \"cargo test\""),
            "cargo test"
        );
        assert_eq!(display_command("sh -l -c ls"), "ls");
        assert_eq!(display_command("ls -la"), "ls -la");
        assert_eq!(display_command("bash script.sh"), "bash script.sh");
    }

    #[test]
    fn parsed_command_actions_give_readable_titles() {
        let read =
            json!({"commandActions": [{"type": "read", "path": "src/main.rs", "name": "main.rs"}]});

        let list = json!({"commandActions": [{"type": "listFiles", "path": null}]});
        let search = json!({"commandActions": [{"type": "search", "query": "fn main"}]});

        assert_eq!(
            command_label(&read, "sed -n 1p src/main.rs"),
            ("Read src/main.rs".to_owned(), "read")
        );
        assert_eq!(
            command_label(&list, "ls"),
            ("List files".to_owned(), "search")
        );
        assert_eq!(
            command_label(&search, "rg"),
            ("Search fn main".to_owned(), "search")
        );
        assert_eq!(
            command_label(&json!({}), "git status"),
            ("git status".to_owned(), "execute")
        );
    }
}
