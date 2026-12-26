//! Reply lines the daemon writes: never longer than the line limit the bridge reads.

use serde_json::{Value, json};

/// The longest line either side may send.
pub(super) const LINE_MAX: usize = 1024 * 1024;

/// The reply to request `id`. A text that would not fit in one line is cut, with a note.
pub(super) fn tool_reply(id: &Value, ok: bool, text: &str) -> Value {
    // The id is the client's own: a huge one is not echoed.
    let id = if id.to_string().len() > 1024 {
        &Value::Null
    } else {
        id
    };
    let whole = json!({"id": id, "ok": ok, "text": text});

    if whole.to_string().len() < LINE_MAX {
        return whole;
    }

    let mut budget = LINE_MAX - 2048;

    loop {
        let reply = json!({"id": id, "ok": ok, "text": cut(text, budget)});

        // JSON escaping can make a cut text longer: shrink until the line fits.
        if budget == 0 || reply.to_string().len() < LINE_MAX {
            return reply;
        }

        budget -= budget / 4 + 1;
    }
}

const NOTE: &str = "\n... (cut at 1 MiB)";

/// The first `budget` bytes of `text` (to a character boundary) and the note.
fn cut(text: &str, budget: usize) -> String {
    let end = (0..=budget.min(text.len()))
        .rev()
        .find(|at| text.is_char_boundary(*at))
        .unwrap_or(0);

    format!("{}{NOTE}", &text[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_huge_text_is_cut_so_the_line_stays_valid_and_under_the_limit() {
        // Quotes double in JSON: the cut must account for the escaping.
        for text in ["a".repeat(3 * LINE_MAX), "\"".repeat(2 * LINE_MAX)] {
            let reply = tool_reply(&json!(7), true, &text);
            let line = format!("{reply}\n");

            assert!(line.len() <= LINE_MAX, "{} bytes", line.len());

            let parsed: Value = serde_json::from_str(&line).unwrap();

            assert_eq!(parsed["id"], 7);
            assert!(parsed["text"].as_str().unwrap().ends_with("(cut at 1 MiB)"));
        }
    }

    #[test]
    fn a_short_text_is_untouched() {
        assert_eq!(tool_reply(&json!(1), false, "no")["text"], "no");
    }
}
