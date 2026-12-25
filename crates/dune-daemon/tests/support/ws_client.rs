//! A WebSocket client speaking the dune wire, for the tests.

use std::collections::VecDeque;
use std::time::Duration;

use dune_proto::{ClientFrame, Command, CommandFrame, Envelope, Hello, Welcome};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

const TIMEOUT: Duration = Duration::from_secs(5);

pub struct WsClient {
    pub(super) stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
    /// Events [`WsClient::request_keeping`] read past; [`WsClient::next_envelope`] returns them
    /// first.
    kept: VecDeque<Envelope>,
}

impl WsClient {
    pub(super) fn new(stream: WebSocketStream<MaybeTlsStream<TcpStream>>) -> WsClient {
        WsClient {
            stream,
            kept: VecDeque::new(),
        }
    }

    /// Sends text, returning the error instead of panicking (the server may
    /// drop the connection while it is being written).
    pub async fn try_send_text(&mut self, text: String) -> Result<(), tungstenite::Error> {
        self.stream.send(Message::text(text)).await
    }

    /// Sends `hello` and reads the answer: `true` for a welcome, `false`
    /// when the server closed or failed the connection instead.
    pub async fn try_hello(&mut self) -> bool {
        let hello = ClientFrame::Hello(Hello {
            protocol: dune_proto::PROTOCOL_MAX,
            client: "test".into(),
            resume_from: None,
            resume_run: None,
        });

        if self
            .try_send_text(serde_json::to_string(&hello).unwrap())
            .await
            .is_err()
        {
            return false;
        }

        loop {
            match self.next_raw(TIMEOUT).await {
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Text(_))) => return true,
                _ => return false,
            }
        }
    }

    pub async fn send_ping(&mut self) {
        self.stream
            .send(Message::Ping(Vec::new().into()))
            .await
            .unwrap();
    }

    /// The next frame as the library reports it, pings included; `None` when
    /// the stream ended.
    pub async fn next_raw(
        &mut self,
        within: Duration,
    ) -> Option<Result<Message, tungstenite::Error>> {
        tokio::time::timeout(within, self.stream.next())
            .await
            .expect("timed out waiting for the stream")
    }

    /// Reads for `period`, answering pings, and fails on anything but pings
    /// and pongs or the end of the stream.
    pub async fn stay_idle(&mut self, period: Duration) {
        let deadline = tokio::time::Instant::now() + period;

        while let Ok(next) = tokio::time::timeout_at(deadline, self.stream.next()).await {
            match next {
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                other => panic!("expected only pings while idle, got {other:?}"),
            }
        }
    }

    pub async fn send_text(&mut self, text: String) {
        self.stream.send(Message::text(text)).await.unwrap();
    }

    pub async fn send_frame(&mut self, frame: &ClientFrame) {
        self.send_text(serde_json::to_string(frame).unwrap()).await;
    }

    pub async fn send_hello(&mut self, protocol: u32, resume_from: Option<u64>) {
        self.send_hello_resuming(protocol, resume_from, None).await;
    }

    async fn send_hello_resuming(
        &mut self,
        protocol: u32,
        resume_from: Option<u64>,
        resume_run: Option<&str>,
    ) {
        let hello = Hello {
            protocol,
            client: "test".into(),
            resume_from,
            resume_run: resume_run.map(str::to_owned),
        };

        self.send_frame(&ClientFrame::Hello(hello)).await;
    }

    pub async fn hello(&mut self, resume_from: Option<u64>) -> Welcome {
        self.resume(resume_from, None).await
    }

    /// Sends `hello` resuming after `resume_from` of the run `resume_run`.
    pub async fn resume(&mut self, resume_from: Option<u64>, resume_run: Option<&str>) -> Welcome {
        self.send_hello_resuming(dune_proto::PROTOCOL_MAX, resume_from, resume_run)
            .await;

        serde_json::from_str(&self.next_text().await).unwrap()
    }

    /// Sends a command and returns the reply of its `result` event, skipping
    /// any other event that arrives first.
    pub async fn request(&mut self, id: &str, command: Command) -> dune_proto::Reply {
        self.send_command(id, command).await;

        loop {
            if let dune_proto::Event::Result(data) = self.next_envelope().await.event {
                assert_eq!(data.id, id);

                return data.reply;
            }
        }
    }

    /// Sends a command and returns its answer (a `result` or an `error`); the other events read
    /// meanwhile are kept for [`WsClient::next_envelope`]. Answers that run off the connection's
    /// loop may come after live events they caused.
    pub async fn request_keeping(&mut self, id: &str, command: Command) -> dune_proto::Event {
        self.send_command(id, command).await;

        let mut read = VecDeque::new();

        loop {
            let envelope = match self.kept.pop_front() {
                Some(envelope) => envelope,
                None => self.read_envelope().await,
            };

            match &envelope.event {
                dune_proto::Event::Result(data) if data.id == id => {}
                dune_proto::Event::Error(data) if data.id.as_deref() == Some(id) => {}
                _ => {
                    read.push_back(envelope);

                    continue;
                }
            }

            read.extend(self.kept.drain(..));
            self.kept = read;

            return envelope.event;
        }
    }

    pub async fn send_command(&mut self, id: &str, command: Command) {
        let frame = CommandFrame {
            id: id.to_owned(),
            command,
        };

        self.send_frame(&ClientFrame::Command(frame)).await;
    }

    /// Next frame that is not a ping or pong.
    pub async fn next_message(&mut self) -> Message {
        loop {
            let next = tokio::time::timeout(TIMEOUT, self.stream.next())
                .await
                .expect("timed out waiting for a frame")
                .expect("stream ended")
                .expect("websocket error");

            if !matches!(next, Message::Ping(_) | Message::Pong(_)) {
                return next;
            }
        }
    }

    pub async fn next_text(&mut self) -> String {
        match self.next_message().await {
            Message::Text(text) => text.as_str().to_owned(),
            other => panic!("expected text, got {other:?}"),
        }
    }

    pub async fn next_envelope(&mut self) -> Envelope {
        match self.kept.pop_front() {
            Some(envelope) => envelope,
            None => self.read_envelope().await,
        }
    }

    async fn read_envelope(&mut self) -> Envelope {
        serde_json::from_str(&self.next_text().await).unwrap()
    }

    /// Waits for the server's close frame and returns its code.
    pub async fn close_code(&mut self, within: Duration) -> u16 {
        let deadline = tokio::time::Instant::now() + within;

        loop {
            let next = tokio::time::timeout_at(deadline, self.stream.next())
                .await
                .expect("timed out waiting for close");

            match next {
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(Some(frame)))) => return u16::from(frame.code),
                other => panic!("expected a close frame, got {other:?}"),
            }
        }
    }

    /// Whether the stream ends (closed, reset or finished) within `within`,
    /// skipping pings and pongs; `false` if any other frame arrives.
    pub async fn ends(&mut self, within: Duration) -> bool {
        loop {
            match self.next_raw(within).await {
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(_)) | Err(_)) | None => return true,
                Some(Ok(_)) => return false,
            }
        }
    }
}
