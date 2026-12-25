//! What a client sees of a spawner's error message.

use std::path::Path;

/// How much of a spawner's message a client sees.
const CLIENT_MESSAGE_BYTES: usize = 512;

/// A spawner's message as shown to the client: the projects root hidden (only where it is a whole
/// path prefix), cut from the front to [`CLIENT_MESSAGE_BYTES`] on a char boundary, since the
/// cause (git's `fatal:` line) comes last.
pub(super) fn client_message(message: &str, root: Option<&Path>) -> String {
    let hidden = match root {
        Some(root) => hide_root(message, &root.display().to_string()),
        None => message.to_owned(),
    };

    if hidden.len() <= CLIENT_MESSAGE_BYTES {
        return hidden;
    }

    // Room for the ellipsis, which is three bytes.
    let mut start = hidden.len() - (CLIENT_MESSAGE_BYTES - '…'.len_utf8());

    while !hidden.is_char_boundary(start) {
        start += 1;
    }

    format!("…{}", hidden.get(start..).unwrap_or_default())
}

/// Replaces `root` with `<projects>` where it is followed by `/` or the end of the text.
fn hide_root(message: &str, root: &str) -> String {
    if root.is_empty() {
        return message.to_owned();
    }

    let mut out = String::with_capacity(message.len());
    let mut rest = message;

    while let Some(at) = rest.find(root) {
        let (before, found) = rest.split_at(at);
        let after = found.get(root.len()..).unwrap_or_default();

        out.push_str(before);

        if after.is_empty() || after.starts_with('/') {
            out.push_str("<projects>");
        } else {
            out.push_str(root);
        }

        rest = after;
    }

    out.push_str(rest);

    out
}
