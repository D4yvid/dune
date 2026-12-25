//! `dune client`: a debug client for the WebSocket API. It logs in, reads one JSON command per
//! stdin line and prints every server event as one JSON line on stdout.

use std::collections::HashSet;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, bail};
use clap::Args;
use dune_proto::{ClientFrame, Command, CommandFrame, Hello, PROTOCOL_MAX};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncBufReadExt, BufReader, Lines, Stdin};
use tokio::net::TcpStream;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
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
    /// Server base URL (`http://host:port` or `ws://host:port`).
    #[arg(long, env = "DUNE_URL", default_value = "http://127.0.0.1:7420")]
    pub url: String,
    /// Read the owner password as the first stdin line when there is no stored token.
    #[arg(long)]
    pub password_stdin: bool,
    /// Where the device token is kept (mode 0600) for the next run.
    #[arg(long)]
    pub token_file: Option<PathBuf>,
}

/// Runs the client until stdin ends and the replies are in.
pub async fn execute(args: ClientArgs) -> anyhow::Result<()> {
    let mut input = BufReader::new(tokio::io::stdin()).lines();
    let token = token(&args, &mut input).await?;
    let ws = connect(&args.url, &token).await?;

    converse(ws, input).await
}

/// The stored token, or a fresh one from a login (stored when a token file is set).
async fn token(args: &ClientArgs, input: &mut Input) -> anyhow::Result<String> {
    if let Some(path) = &args.token_file
        && let Ok(stored) = std::fs::read_to_string(path)
        && !stored.trim().is_empty()
    {
        return Ok(stored.trim().to_owned());
    }

    if !args.password_stdin {
        bail!("no stored token: pass --password-stdin and the owner password as the first line");
    }

    let password = input
        .next_line()
        .await?
        .context("expected the owner password as the first stdin line")?;
    let token = login(&args.url, &password).await?;

    if let Some(path) = &args.token_file {
        store_token(path, &token)?;
    }

    Ok(token)
}

fn store_token(path: &Path, token: &str) -> anyhow::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .with_context(|| format!("cannot write {}", path.display()))?;

    writeln!(file, "{token}")?;

    Ok(())
}

/// `base` with its scheme switched between HTTP and WebSocket.
fn with_scheme(base: &str, http: bool) -> String {
    let base = base.trim_end_matches('/');
    let pairs = [("ws://", "http://"), ("wss://", "https://")];

    for (ws, plain) in pairs {
        let (from, to) = if http { (ws, plain) } else { (plain, ws) };

        if let Some(rest) = base.strip_prefix(from) {
            return format!("{to}{rest}");
        }
    }

    base.to_owned()
}

async fn login(url: &str, password: &str) -> anyhow::Result<String> {
    let response = reqwest::Client::new()
        .post(format!("{}/v1/auth/login", with_scheme(url, true)))
        .json(&serde_json::json!({ "password": password, "device_name": DEVICE_NAME }))
        .send()
        .await
        .context("the login request failed")?;
    let status = response.status();

    if !status.is_success() {
        bail!("login refused: {status}");
    }

    response
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find_map(|cookie| cookie.split(';').next()?.strip_prefix(DEVICE_COOKIE))
        .map(str::to_owned)
        .context("the login answer has no device cookie")
}

async fn connect(url: &str, token: &str) -> anyhow::Result<Ws> {
    let mut request = format!("{}/v1/ws", with_scheme(url, false)).into_client_request()?;

    request.headers_mut().insert(
        "authorization",
        HeaderValue::from_str(&format!("Bearer {token}"))?,
    );

    let (ws, _) = tokio_tungstenite::connect_async(request)
        .await
        .context("cannot open the WebSocket (is the token still valid?)")?;

    Ok(ws)
}

/// The ids of the commands sent and not yet answered, and the next id number.
#[derive(Default)]
struct Outstanding {
    ids: HashSet<String>,
    sent: u32,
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

async fn converse(mut ws: Ws, mut input: Input) -> anyhow::Result<()> {
    let hello = ClientFrame::Hello(Hello {
        protocol: PROTOCOL_MAX,
        client: DEVICE_NAME.to_owned(),
        resume_from: None,
        resume_run: None,
    });

    ws.send(Message::text(serde_json::to_string(&hello)?))
        .await?;

    let mut outstanding = Outstanding::default();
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
                Some(message) => print_frame(&mut outstanding, message?)?,
                None => bail!("the server closed the connection"),
            },
            () = expired(deadline) => break,
        }
    }

    // A failed close is not worth reporting: the output is complete.
    let _ = ws.close(None).await;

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
    if line.trim().is_empty() {
        return Ok(());
    }

    let command: Command =
        serde_json::from_str(line).with_context(|| format!("not a command: {line}"))?;
    let frame = ClientFrame::Command(CommandFrame {
        id: outstanding.next_id(),
        command,
    });

    ws.send(Message::text(serde_json::to_string(&frame)?))
        .await?;

    Ok(())
}

fn print_frame(outstanding: &mut Outstanding, message: Message) -> anyhow::Result<()> {
    match message {
        Message::Text(text) => {
            println!("{text}");
            outstanding.answered(text.as_str());
        }
        Message::Close(_) => bail!("the server closed the connection"),
        _ => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scheme_switches_between_http_and_websocket() {
        assert_eq!(with_scheme("ws://h:1/", true), "http://h:1");
        assert_eq!(with_scheme("wss://h", true), "https://h");
        assert_eq!(with_scheme("http://h:1", false), "ws://h:1");
        assert_eq!(with_scheme("https://h", false), "wss://h");
        assert_eq!(with_scheme("http://h", true), "http://h");
    }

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
