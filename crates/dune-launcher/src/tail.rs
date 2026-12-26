//! The ends of logs and outputs, read with a bounded memory: the last lines of a file or a
//! stream, for error messages. Shared by the launcher and the daemon's direct spawner.

use std::io::{Read, Seek, SeekFrom};

use tokio::io::{AsyncRead, AsyncReadExt};

/// The bytes at the end of a file worth reading for its last lines.
pub const TAIL_BYTES: usize = 64 << 10;

/// The last `count` lines of `text`, joined by newlines.
pub fn last_lines(text: &str, count: usize) -> String {
    let all: Vec<&str> = text.lines().collect();

    all.get(all.len().saturating_sub(count)..)
        .unwrap_or_default()
        .join("\n")
}

/// The last `lines` lines of `file`, reading at most its last [`TAIL_BYTES`]; empty when it
/// cannot be read.
pub fn file_tail(file: &mut (impl Read + Seek), lines: usize) -> String {
    let cap = u64::try_from(TAIL_BYTES).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    let read = file
        .seek(SeekFrom::End(0))
        .and_then(|end| file.seek(SeekFrom::Start(end.saturating_sub(cap))))
        .and_then(|_| file.take(cap).read_to_end(&mut bytes));

    if read.is_err() {
        return String::new();
    }

    last_lines(&String::from_utf8_lossy(&bytes), lines)
}

/// The last `cap` bytes of `bytes` as text, trimmed.
pub fn byte_tail(bytes: &[u8], cap: usize) -> String {
    let start = bytes.len().saturating_sub(cap);

    String::from_utf8_lossy(bytes.get(start..).unwrap_or_default())
        .trim()
        .to_owned()
}

/// The last `cap` bytes of a stream, never holding more than `cap` of it in memory.
pub async fn read_capped(stream: Option<impl AsyncRead + Unpin>, cap: usize) -> Vec<u8> {
    let mut kept: Vec<u8> = Vec::new();

    for_each_chunk(stream, |chunk| {
        kept.extend_from_slice(chunk);

        if kept.len() > cap {
            kept.drain(..kept.len() - cap);
        }
    })
    .await;

    kept
}

/// The first `cap` bytes of a stream, reading (and dropping) the rest to its end, so the writer
/// never blocks on a full pipe.
pub async fn read_head(stream: Option<impl AsyncRead + Unpin>, cap: usize) -> Vec<u8> {
    let mut kept: Vec<u8> = Vec::new();

    for_each_chunk(stream, |chunk| {
        let room = cap.saturating_sub(kept.len()).min(chunk.len());

        kept.extend_from_slice(chunk.get(..room).unwrap_or_default());
    })
    .await;

    kept
}

/// Calls `take` with each chunk read from `stream`, until its end or a read error.
pub(crate) async fn for_each_chunk(
    stream: Option<impl AsyncRead + Unpin>,
    mut take: impl FnMut(&[u8]),
) {
    let Some(mut stream) = stream else {
        return;
    };

    let mut buffer = [0u8; 8192];

    while let Ok(read) = stream.read(&mut buffer).await {
        let Some(chunk) = buffer.get(..read).filter(|chunk| !chunk.is_empty()) else {
            break;
        };

        take(chunk);
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read, Seek, SeekFrom};

    use super::*;

    /// A reader that counts the bytes read from it.
    struct Counting {
        inner: Cursor<Vec<u8>>,
        read: usize,
    }

    impl Read for Counting {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let read = Read::read(&mut self.inner, buf)?;

            self.read += read;

            Ok(read)
        }
    }

    impl Seek for Counting {
        fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
            self.inner.seek(pos)
        }
    }

    #[test]
    fn the_last_lines_of_a_text() {
        assert_eq!(last_lines("a\nb\nc\n", 2), "b\nc");
        assert_eq!(last_lines("a", 5), "a");
        assert_eq!(last_lines("", 5), "");
    }

    #[test]
    fn a_file_tail_reads_only_the_end_of_a_big_file() {
        let mut text = "x".repeat(1 << 20);

        text.push_str("\nline 1\nline 2\n");

        let mut file = Counting {
            inner: Cursor::new(text.into_bytes()),
            read: 0,
        };

        assert_eq!(file_tail(&mut file, 2), "line 1\nline 2");
        assert!(file.read <= TAIL_BYTES, "read {} bytes", file.read);
    }

    #[test]
    fn a_byte_tail_keeps_the_last_bytes_trimmed() {
        assert_eq!(byte_tail(b"  hello world \n", 7), "world");
        assert_eq!(byte_tail(b"short", 100), "short");
    }

    #[tokio::test]
    async fn a_capped_reader_keeps_only_the_last_bytes() {
        let data: Vec<u8> = (0..200_000u32)
            .map(|n| u8::try_from(n % 251).unwrap())
            .collect();
        let kept = read_capped(Some(&data[..]), 1000).await;

        assert_eq!(kept.len(), 1000);
        assert_eq!(kept, data[data.len() - 1000..]);
        assert!(read_capped(None::<&[u8]>, 10).await.is_empty());
    }

    #[tokio::test]
    async fn a_head_reader_keeps_only_the_first_bytes() {
        let data: Vec<u8> = (0..200_000u32)
            .map(|n| u8::try_from(n % 251).unwrap())
            .collect();
        let kept = read_head(Some(&data[..]), 1000).await;

        assert_eq!(kept, data[..1000]);
        assert_eq!(read_head(Some(&b"ab"[..]), 1000).await, b"ab");
        assert!(read_head(None::<&[u8]>, 10).await.is_empty());
    }
}
