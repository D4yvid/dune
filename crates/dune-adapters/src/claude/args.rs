// Adapted from moe (crates/moe-adapters/src/claude.rs), AGPL-3.0-only.
//! The arguments `claude` starts with.

use crate::Choice;

/// Claude Code's permission mode when dune picked none.
const DEFAULT_MODE: &str = "bypassPermissions";

/// The stream-json protocol, then the session's choices, in a fixed order.
pub(super) fn claude_args(choice: &Choice) -> Vec<String> {
    let mut args: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--permission-prompt-tool",
        "stdio",
        // Lets a later set_permission_mode bypassPermissions through.
        "--allow-dangerously-skip-permissions",
        // Echoes each user message (with our uuid) when the CLI takes it in: how a steer is
        // known to have joined.
        "--replay-user-messages",
    ]
    .map(str::to_owned)
    .to_vec();

    if let Some(model) = &choice.model {
        args.extend(["--model".to_owned(), model.clone()]);
    }

    let mode = choice.permission_mode.as_deref().unwrap_or(DEFAULT_MODE);

    args.extend(["--permission-mode".to_owned(), mode.to_owned()]);

    if let Some(resume) = &choice.resume {
        tracing::info!(session = %resume, "resuming the claude session");
        args.extend(["--resume".to_owned(), resume.clone()]);
    }

    // Without it, -p sends no thinking text at all.
    args.extend(["--thinking-display".to_owned(), "summarized".to_owned()]);

    if let Some(instructions) = &choice.instructions {
        args.extend(["--append-system-prompt".to_owned(), instructions.clone()]);
    }

    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tail(choice: &Choice) -> Vec<String> {
        claude_args(choice).split_off(11)
    }

    #[test]
    fn the_permission_mode_defaults_to_bypass_and_thinking_is_summarized() {
        assert_eq!(
            tail(&Choice::default()),
            [
                "--permission-mode",
                "bypassPermissions",
                "--thinking-display",
                "summarized"
            ]
        );
    }

    #[test]
    fn instructions_come_last() {
        let choice = Choice {
            model: Some("opus".to_owned()),
            instructions: Some("Be brief.".to_owned()),
            ..Choice::default()
        };

        let args = tail(&choice);

        assert_eq!(&args[..2], ["--model", "opus"]);
        assert_eq!(
            &args[args.len() - 2..],
            ["--append-system-prompt", "Be brief."]
        );
    }
}
