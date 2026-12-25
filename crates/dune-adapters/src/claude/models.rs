// Adapted from moe (crates/moe-adapters/src/claude.rs), AGPL-3.0-only.
//! The models Claude Code offers, and the one a session runs.

use std::path::PathBuf;

use serde_json::{Value, json};

/// Full id: the CLI accepts it on accounts that have Fable; the short alias is unverified.
const FABLE: &str = "claude-fable-5-2";
const LISTED: [&str; 4] = ["opus", FABLE, "sonnet", "haiku"];

/// ACP `SessionModelState`: `current` is the session's pick, else Claude Code's configured model,
/// else `opus`.
pub(super) fn models(current: Option<String>) -> Value {
    let current = current
        .or_else(configured_model)
        .unwrap_or_else(|| "opus".to_owned());

    let mut list: Vec<Value> = LISTED
        .iter()
        .map(|id| json!({"modelId": id, "name": pretty_model(id)}))
        .collect();

    if !LISTED.contains(&current.as_str()) {
        list.insert(
            0,
            json!({"modelId": current, "name": pretty_model(&current)}),
        );
    }

    json!({"currentModelId": current, "availableModels": list})
}

/// `model` from Claude Code's `settings.json`: in `$CLAUDE_CONFIG_DIR` (a profile) when set, else
/// in `~/.claude`.
fn configured_model() -> Option<String> {
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".claude")))?;

    let text = std::fs::read_to_string(dir.join("settings.json")).ok()?;
    let settings: Value = serde_json::from_str(&text).ok()?;

    settings["model"].as_str().map(str::to_owned)
}

/// "claude-opus-5-5" → "Opus 5.5", "sonnet[1m]" → "Sonnet (1M)", "opus" → "Opus".
fn pretty_model(id: &str) -> String {
    let (base, context) = id.split_once('[').map_or((id, None), |(base, rest)| {
        (base, Some(rest.trim_end_matches(']').to_uppercase()))
    });

    let base = base.trim_start_matches("claude-");
    let mut parts = base.split('-');
    let family = parts.next().unwrap_or(base);
    let version: Vec<&str> = parts
        .take_while(|part| part.len() <= 2 && part.chars().all(|c| c.is_ascii_digit()))
        .collect();

    let mut chars = family.chars();
    let mut name = chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect::<String>())
        .unwrap_or_default();

    // Fable is shown without its version, like the picker's other families.
    if !version.is_empty() && family != "fable" {
        name = format!("{name} {}", version.join("."));
    }

    match context {
        Some(context) => format!("{name} ({context})"),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_names() {
        assert_eq!(pretty_model("claude-opus-5-5"), "Opus 5.5");
        assert_eq!(pretty_model("sonnet[1m]"), "Sonnet (1M)");
        assert_eq!(pretty_model("opus"), "Opus");
        assert_eq!(pretty_model("claude-fable-5-2"), "Fable");
    }

    #[test]
    fn the_session_model_is_current_and_listed_first_when_unknown() {
        let known = models(Some("sonnet".to_owned()));
        let other = models(Some("claude-opus-5-5".to_owned()));

        assert_eq!(known["currentModelId"], "sonnet");
        assert_eq!(known["availableModels"][0]["modelId"], "opus");
        assert_eq!(
            other["availableModels"][0],
            json!({"modelId": "claude-opus-5-5", "name": "Opus 5.5"})
        );
    }
}
