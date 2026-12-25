//! A light scan of the head of an oversized line for its top-level JSON-RPC `"id"`.

/// The numeric top-level `"id"` of a JSON object that may be cut short, if it shows in `head`.
pub(super) fn top_level_id(head: &str) -> Option<u64> {
    let bytes = head.as_bytes();
    let mut depth = 0usize;
    let mut at = 0usize;

    while at < bytes.len() {
        match bytes[at] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.saturating_sub(1),
            b'"' => {
                let end = string_end(bytes, at)?;

                if depth == 1 && &bytes[at + 1..end] == b"id" {
                    return number_after_colon(bytes, end + 1);
                }

                at = end;
            }
            _ => {}
        }

        at += 1;
    }

    None
}

/// The index of the quote closing the string that opens at `open`.
fn string_end(bytes: &[u8], open: usize) -> Option<usize> {
    let mut at = open + 1;

    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 1,
            b'"' => return Some(at),
            _ => {}
        }

        at += 1;
    }

    None
}

fn number_after_colon(bytes: &[u8], from: usize) -> Option<u64> {
    let rest = std::str::from_utf8(&bytes[from..]).ok()?.trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();

    if digits.len() == rest.len() {
        // The number may continue past the cut.
        return None;
    }

    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::top_level_id;

    #[test]
    fn finds_the_top_level_id_wherever_it_sits() {
        assert_eq!(
            top_level_id(r#"{"jsonrpc":"2.0","id":42,"result":"aa"#),
            Some(42)
        );
        assert_eq!(top_level_id(r#"{"result":{"id":7},"id" : 9,"x":"#), Some(9));
    }

    #[test]
    fn ignores_nested_and_quoted_ids_and_cut_numbers() {
        assert_eq!(top_level_id(r#"{"params":{"id":7},"x":"\"id\":8"#), None);
        assert_eq!(top_level_id(r#"{"id":12"#), None);
        assert_eq!(top_level_id(r#"{"id":"str","a":1}"#), None);
    }
}
