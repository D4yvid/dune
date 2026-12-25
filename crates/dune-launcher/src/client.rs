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
    let mut stream = UnixStream::connect(socket).await?;

    stream
        .write_all(format!("{}\n", request.to_line()).as_bytes())
        .await?;

    let mut line = String::new();

    BufReader::new(stream.take(REPLY_BYTES))
        .read_line(&mut line)
        .await?;

    Reply::decode(line.trim_end()).map_err(io::Error::other)
}
