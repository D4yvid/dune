//! The client side of the launcher socket: one request, one reply.

use std::io;
use std::path::Path;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

use crate::protocol::{Reply, Request};

/// The longest reply line read.
const REPLY_BYTES: u64 = 256 << 10;

/// Sends `request` to the launcher at `socket` and reads its reply. It waits as long as the
/// launcher works (a clone may take ten minutes); callers set their own deadline.
pub async fn send(socket: &Path, request: &Request) -> io::Result<Reply> {
    let stream = UnixStream::connect(socket).await?;

    exchange(stream, request).await
}

/// Sends `request` on a connected `stream` and reads the reply. The launcher refuses a peer
/// that fails its credential check without reading its request: when its reply and close
/// beat the write, the write fails (`EPIPE`) but the reply is still there to read.
pub async fn exchange(mut stream: UnixStream, request: &Request) -> io::Result<Reply> {
    let written = stream
        .write_all(format!("{}\n", request.to_line()).as_bytes())
        .await;

    if let Err(error) = written {
        if !matches!(
            error.kind(),
            io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
        ) {
            return Err(error);
        }

        return read_reply(stream).await.map_err(|_| error);
    }

    read_reply(stream).await
}

/// The longest line `send_streaming` reads, a progress line or the reply.
const STREAM_LINE_BYTES: usize = 4 << 10;

#[derive(serde::Deserialize)]
struct ProgressLine {
    progress: String,
    /// The lines the launcher dropped before this one.
    #[serde(default)]
    skipped: u32,
}

/// Sends `request` and reads the lines the launcher streams: each `{"progress":"<line>"}` (with
/// `"skipped":<n>` when lines were dropped before it) goes to `on_progress` as the line and `n`;
/// the first other line is the reply. Each line is capped (a longer one is an `InvalidData`
/// error), not the stream: an install prints for as long as it runs. Callers set their own
/// deadline.
pub async fn send_streaming(
    socket: &Path,
    request: &Request,
    mut on_progress: impl FnMut(String, u32),
) -> io::Result<Reply> {
    let mut stream = UnixStream::connect(socket).await?;

    stream
        .write_all(format!("{}\n", request.to_line()).as_bytes())
        .await?;

    let mut reader = BufReader::new(stream);

    loop {
        let line = read_capped_line(&mut reader).await?;

        match serde_json::from_str::<ProgressLine>(&line) {
            Ok(progress) => on_progress(progress.progress, progress.skipped),
            Err(_) => return Reply::decode(&line).map_err(io::Error::other),
        }
    }
}

/// One line without its newline, at most [`STREAM_LINE_BYTES`] long.
async fn read_capped_line(reader: &mut BufReader<UnixStream>) -> io::Result<String> {
    let cap = u64::try_from(STREAM_LINE_BYTES + 1).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    let read = (&mut *reader)
        .take(cap)
        .read_until(b'\n', &mut bytes)
        .await?;

    if read == 0 {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
    }

    if bytes.len() > STREAM_LINE_BYTES && bytes.last() != Some(&b'\n') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "a launcher line is longer than 4 KiB",
        ));
    }

    String::from_utf8(bytes)
        .map(|line| line.trim_end().to_owned())
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

async fn read_reply(stream: UnixStream) -> io::Result<Reply> {
    let mut line = String::new();
    let read = BufReader::new(stream.take(REPLY_BYTES))
        .read_line(&mut line)
        .await;

    if read? == 0 {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
    }

    Reply::decode(line.trim_end()).map_err(io::Error::other)
}
