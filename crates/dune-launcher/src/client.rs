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
