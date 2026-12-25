//! `dune client`: a debug client for the WebSocket API. It logs in, reads one JSON command per
//! stdin line and prints every server event as one JSON line on stdout.

mod auth;

use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, bail};
use clap::Args;
use dune_proto::{ClientFrame, Command, CommandFrame, Hello, PROTOCOL_MAX};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncBufReadExt, BufReader, Lines, Stdin};
use tokio::net::TcpStream;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

/// How long the end of stdin waits for the replies still outstanding.
const REPLY_WAIT: Duration = Duration::from_secs(10);
/// The device name the client logs in with.
const DEVICE_NAME: &str = "dune-client";
const DEVICE_COOKIE: &str = "dune_device=";

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;
type Input = Lines<BufReader<Stdin>>;

#[derive(Debug, Args)]
pub struct ClientArgs {
    /// Server base URL (`http://host:port` or `ws://host:port`). Plain HTTP only: run the client
    /// inside the container.
    #[arg(long, env = "DUNE_URL", default_value = "http://127.0.0.1:7420")]
    pub url: String,
    /// Read the owner password as the first stdin line (always consumed); it is used when there is
    /// no stored token or the stored one is rejected.
    #[arg(long)]
    pub password_stdin: bool,
    /// Where the device token is kept (mode 0600) for the next run.
    #[arg(long)]
    pub token_file: Option<PathBuf>,
}

/// Runs the client until stdin ends and the replies are in.
pub async fn execute(args: ClientArgs) -> anyhow::Result<()> {
    auth::check_url(&args.url)?;

    let mut input = BufReader::new(tokio::io::stdin()).lines();
    let password = if args.password_stdin {
        let line = input
            .next_line()
            .await?
            .context("expected the owner password as the first stdin line")?;

        Some(line)
    } else {
        None
    };
    let ws = auth::open(&args, password.as_deref()).await?;

    // The password line counts: error messages give real stdin line numbers.
    converse(ws, input, u32::from(password.is_some())).await
}

/// The ids of the commands sent and not yet answered, and the next id number.
#[derive(Default)]
struct Outstanding {
    ids: HashSet<String>,
    sent: u32,
    /// Stdin lines read, and how many of them were not commands.
    lines: u32,
    bad: u32,
}

impl Outstanding {
    fn next_id(&mut self) -> String {
        self.sent += 1;

        let id = format!("c{}", self.sent);

        self.ids.insert(id.clone());

        id
    }

    /// Forgets the command a `result` or `error` frame answers.
    fn answered(&mut self, text: &str) {
        let Ok(frame) = serde_json::from_str::<serde_json::Value>(text) else {
            return;
        };

        if matches!(frame["type"].as_str(), Some("result" | "error"))
            && let Some(id) = frame["data"]["id"].as_str()
        {
            self.ids.remove(id);
        }
    }
}

async fn converse(mut ws: Ws, mut input: Input, read: u32) -> anyhow::Result<()> {
    let hello = ClientFrame::Hello(Hello {
        protocol: PROTOCOL_MAX,
        client: DEVICE_NAME.to_owned(),
        resume_from: None,
        resume_run: None,
    });

    ws.send(Message::text(serde_json::to_string(&hello)?))
        .await?;

    let mut outstanding = Outstanding {
        lines: read,
        ..Outstanding::default()
    };
    let mut deadline: Option<Instant> = None;

    loop {
        if deadline.is_some() && outstanding.ids.is_empty() {
            break;
        }

        tokio::select! {
            line = input.next_line(), if deadline.is_none() => match line? {
                Some(line) => send_command(&mut ws, &mut outstanding, &line).await?,
                None => deadline = Some(Instant::now() + REPLY_WAIT),
            },
            message = ws.next() => match message {
                Some(message) => if !print_frame(&mut outstanding, message?)? {
                    break;
                },
                None => bail!("the server closed the connection"),
            },
            () = expired(deadline) => break,
        }
    }

    // A failed close is not worth reporting: the output is complete.
    let _ = ws.close(None).await;

    if outstanding.bad > 0 {
        bail!("{} stdin line(s) were not commands", outstanding.bad);
    }

    Ok(())
}

async fn expired(deadline: Option<Instant>) {
    match deadline {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

async fn send_command(
    ws: &mut Ws,
    outstanding: &mut Outstanding,
    line: &str,
) -> anyhow::Result<()> {
    outstanding.lines += 1;

    if line.trim().is_empty() {
        return Ok(());
    }

    // The line may hold a secret: report where it is, not what it says.
    let Ok(command) = serde_json::from_str::<Command>(line) else {
        eprintln!("not a command (line {})", outstanding.lines);
        outstanding.bad += 1;

        return Ok(());
    };
    let frame = ClientFrame::Command(CommandFrame {
        id: outstanding.next_id(),
        command,
    });

    ws.send(Message::text(serde_json::to_string(&frame)?))
        .await?;

    Ok(())
}

/// Prints a text frame; `false` when stdout is closed, which ends the client.
fn print_frame(outstanding: &mut Outstanding, message: Message) -> anyhow::Result<bool> {
    match message {
        Message::Text(text) => {
            let mut out = std::io::stdout().lock();

            match writeln!(out, "{text}").and_then(|()| out.flush()) {
                Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => return Ok(false),
                other => other?,
            }

            outstanding.answered(text.as_str());
        }
        Message::Close(_) => bail!("the server closed the connection"),
        _ => {}
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_frees_its_command_id() {
        let mut outstanding = Outstanding::default();
        let (first, second) = (outstanding.next_id(), outstanding.next_id());

        assert_eq!((first.as_str(), second.as_str()), ("c1", "c2"));

        outstanding.answered(r#"{"type":"session.item","data":{"id":"c1"}}"#);
        assert_eq!(outstanding.ids.len(), 2);

        outstanding.answered(r#"{"type":"result","data":{"id":"c1","reply":{}}}"#);
        outstanding.answered(r#"{"type":"error","data":{"id":"c2","code":"bad_request"}}"#);
        assert!(outstanding.ids.is_empty());
    }
}
