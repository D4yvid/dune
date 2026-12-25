//! A light scan of the head of an oversized line for its top-level JSON-RPC `"id"`.

/// The numeric top-level `"id"` of a JSON-RPC response that may be cut short, if it shows in
/// `head`. A message with a top-level `"method"` is a request or notification: no match.
pub(super) fn top_level_id(head: &str) -> Option<u64> {
    let bytes = head.as_bytes();
    let mut depth = 0usize;
    let mut at = 0usize;
    let mut id = None;

    while at < bytes.len() {
        match bytes[at] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.saturating_sub(1),
            b'"' => {
                // A string cut by the end of the head ends the scan.
                let Some(end) = string_end(bytes, at) else {
                    break;
                };
                let key = &bytes[at + 1..end];

                if depth == 1 && is_key(bytes, end + 1) {
                    if key == b"method" {
                        return None;
                    }

                    if key == b"id" && id.is_none() {
                        id = number_after_colon(bytes, end + 1);
                    }
                }

                at = end;
            }
            _ => {}
        }

        at += 1;
    }

    id
}

/// Whether a `:` follows, after any whitespace: the string just closed is an object key.
fn is_key(bytes: &[u8], from: usize) -> bool {
    bytes[from..]
        .iter()
        .find(|byte| !byte.is_ascii_whitespace())
        == Some(&b':')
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
    fn a_string_id_value_that_is_not_a_key_does_not_stop_the_scan() {
        assert_eq!(top_level_id(r#"{"a":"id","id":5,"b":1"#), Some(5));
        assert_eq!(top_level_id(r#"["id",{"x":1}]"#), None);
    }

    #[test]
    fn a_message_with_a_method_matches_nothing() {
        assert_eq!(
            top_level_id(r#"{"id":5,"method":"session/update","params":"#),
            None
        );
        assert_eq!(top_level_id(r#"{"method":"x","id":5,"params":"#), None);
    }

    #[test]
    fn ignores_nested_and_quoted_ids_and_cut_numbers() {
        assert_eq!(top_level_id(r#"{"params":{"id":7},"x":"\"id\":8"#), None);
        assert_eq!(top_level_id(r#"{"id":12"#), None);
        assert_eq!(top_level_id(r#"{"id":"str","a":1}"#), None);
    }
}
