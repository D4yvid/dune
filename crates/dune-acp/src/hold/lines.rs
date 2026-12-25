//! Line reading with a hard memory bound: a line over the cap is counted and discarded as it
//! streams in, never buffered whole.

use std::io::{self, BufRead};

#[derive(Debug, PartialEq, Eq)]
pub enum Item {
    Line(String),
    /// A line of this many bytes, over the cap; its content was dropped.
    Oversized(usize),
}

/// What to do with the rest of a line once it is over the cap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overflow {
    /// Read on to the newline and report the whole length (the next line stays usable).
    Drain,
    /// Report at once, mid-line: the caller closes the connection.
    Stop,
}

/// The next line (without its `\n` or `\r\n`), `None` at end of input. Memory stays within
/// `cap` plus one read buffer however long the line is.
pub fn read_capped<R: BufRead>(
    reader: &mut R,
    cap: usize,
    overflow: Overflow,
) -> io::Result<Option<Item>> {
    let mut buf = Vec::new();
    let mut total = 0usize;
    let mut over = false;
    let mut seen = false;

    loop {
        let chunk = match reader.fill_buf() {
            Ok(chunk) => chunk,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };

        if chunk.is_empty() {
            break;
        }

        seen = true;

        let newline = chunk.iter().position(|byte| *byte == b'\n');
        let data = &chunk[..newline.unwrap_or(chunk.len())];
        let used = data.len() + usize::from(newline.is_some());

        total += data.len();

        if over {
            // Already discarding.
        } else if total <= cap {
            buf.extend_from_slice(data);
        } else {
            over = true;
            buf = Vec::new();
        }

        reader.consume(used);

        if newline.is_some() || (over && overflow == Overflow::Stop) {
            break;
        }
    }

    if !seen {
        return Ok(None);
    }

    if over {
        return Ok(Some(Item::Oversized(total)));
    }

    if buf.last() == Some(&b'\r') {
        buf.pop();
    }

    // Invalid UTF-8 becomes U+FFFD (up to three times larger): the cap holds for what is forwarded.
    let text = String::from_utf8_lossy(&buf).into_owned();

    if text.len() > cap {
        return Ok(Some(Item::Oversized(text.len())));
    }

    Ok(Some(Item::Line(text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_all(input: &[u8], cap: usize, buffer: usize) -> Vec<Item> {
        let mut reader = io::BufReader::with_capacity(buffer, input);
        let mut items = Vec::new();

        while let Some(item) = read_capped(&mut reader, cap, Overflow::Drain).unwrap() {
            items.push(item);
        }

        items
    }

    #[test]
    fn splits_lines_and_strips_line_endings() {
        let items = read_all(b"a\r\nbb\n\nlast", 10, 4);

        assert_eq!(
            items,
            [
                Item::Line("a".into()),
                Item::Line("bb".into()),
                Item::Line(String::new()),
                Item::Line("last".into()),
            ]
        );
    }

    #[test]
    fn an_over_cap_line_is_counted_and_the_next_line_survives() {
        let items = read_all(b"aaaaaaaaaaaa\nok\n", 5, 3);

        assert_eq!(items, [Item::Oversized(12), Item::Line("ok".into())]);
    }

    #[test]
    fn stop_reports_an_over_cap_line_without_reading_to_its_end() {
        let mut reader = io::BufReader::with_capacity(4, &b"aaaaaaaaaaaaaaaaaaaa"[..]);
        let item = read_capped(&mut reader, 5, Overflow::Stop).unwrap();

        assert!(matches!(item, Some(Item::Oversized(bytes)) if (6..20).contains(&bytes)));
    }

    #[test]
    fn the_cap_applies_to_the_converted_size_too() {
        // Four invalid bytes become four 3-byte replacement characters.
        let items = read_all(b"\xff\xff\xff\xff\nok\n", 10, 8);

        assert_eq!(items, [Item::Oversized(12), Item::Line("ok".into())]);
    }

    #[test]
    fn a_line_of_exactly_the_cap_is_kept() {
        assert_eq!(read_all(b"abcde\n", 5, 2), [Item::Line("abcde".into())]);
    }
}
