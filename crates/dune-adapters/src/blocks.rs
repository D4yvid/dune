// Adapted from moe (crates/moe-adapters/src/lib.rs), AGPL-3.0-only.
//! Text of ACP prompt blocks, for backends without rich input.

use serde_json::Value;

/// Text of an ACP prompt block; `None` for blocks that carry none (images, audio).
pub fn block_text(block: &Value) -> Option<String> {
    match block["type"].as_str()? {
        "text" => block["text"].as_str().map(str::to_owned),
        "resource_link" => block["uri"].as_str().map(link_mention),
        "resource" => block["resource"]["text"].as_str().map(str::to_owned),
        _ => None,
    }
}

/// `@/abs/path` for a `file://` link (what Claude and Codex both resolve as a path mention); any
/// other URI is mentioned as is. Quoted when the path has a space, so the mention stays one token.
fn link_mention(uri: &str) -> String {
    let Some(rest) = uri.strip_prefix("file://") else {
        return format!("@{uri}");
    };

    let path = percent_decode(rest);

    if path.contains(char::is_whitespace) {
        format!("@\"{path}\"")
    } else {
        format!("@{path}")
    }
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if let Some(byte) = escaped_byte(bytes, index) {
            decoded.push(byte);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

/// The byte a `%XX` escape at `index` stands for.
fn escaped_byte(bytes: &[u8], index: usize) -> Option<u8> {
    if bytes[index] != b'%' {
        return None;
    }

    let digit = |offset: usize| {
        bytes
            .get(index + offset)
            .and_then(|byte| char::from(*byte).to_digit(16))
    };

    let value = digit(1)? * 16 + digit(2)?;

    u8::try_from(value).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_resource_link_becomes_a_path_mention() {
        let spaced = json!({"type": "resource_link", "uri": "file:///home/a/My%20Docs/r%C3%A9sum%C3%A9.pdf"});
        let plain = json!({"type": "resource_link", "uri": "file:///tmp/a.rs"});
        let remote = json!({"type": "resource_link", "uri": "https://x.dev/a"});

        assert_eq!(
            block_text(&spaced).as_deref(),
            Some("@\"/home/a/My Docs/résumé.pdf\"")
        );
        assert_eq!(block_text(&plain).as_deref(), Some("@/tmp/a.rs"));
        assert_eq!(block_text(&remote).as_deref(), Some("@https://x.dev/a"));
    }

    #[test]
    fn text_and_embedded_resources_pass_through_and_images_have_none() {
        assert_eq!(
            block_text(&json!({"type": "text", "text": "hi"})).as_deref(),
            Some("hi")
        );
        assert_eq!(
            block_text(&json!({"type": "resource", "resource": {"text": "body"}})).as_deref(),
            Some("body")
        );
        assert_eq!(block_text(&json!({"type": "image"})), None);
    }
}
