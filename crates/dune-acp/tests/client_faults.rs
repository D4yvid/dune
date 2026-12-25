#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::Path;
use std::time::Duration;

use dune_acp::client::{AcpClient, AcpError, AcpEvent};
use serde_json::json;
use support::{config, join, script, start};

/// A fake holder: accepts one connection, sends `hello`, then runs `then` on the stream.
async fn fake_holder<F, Fut>(dir: &Path, then: F) -> std::path::PathBuf
where
    F: FnOnce(tokio::net::UnixStream) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()> + Send,
{
    use tokio::io::AsyncWriteExt;

    let sock = dir.join("fake.sock");
    let listener = tokio::net::UnixListener::bind(&sock).unwrap();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();

        stream
            .write_all(b"{\"dune_hold\":\"hello\",\"v\":1,\"oldest\":1,\"last\":0}\n")
            .await
            .unwrap();
        then(stream).await;
    });

    sock
}

#[tokio::test(flavor = "multi_thread")]
async fn an_oversized_notification_is_an_event_and_pending_requests_stay_pending() {
    let holder = start(
        &script(
            r#"read a
printf '{"method":"note","params":"'; head -c 9000000 /dev/zero | tr '\0' a; echo '"}'
reply $(idof "$a") '"ok"'
read l"#,
        ),
        config(),
    );

    let (client, mut events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();
    let pending = client.request("one", json!({}));

    assert_eq!(pending.await.unwrap().unwrap(), json!("ok"));

    let seen = events.recv().await;

    assert!(matches!(seen, Some(AcpEvent::Oversized { bytes }) if bytes > 9_000_000));
    client.kill();
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_oversized_response_fails_its_request() {
    let holder = start(
        &script(
            r#"read a
printf '{"jsonrpc":"2.0","id":%s,"result":"' $(idof "$a"); head -c 9000000 /dev/zero | tr '\0' a; echo '"}'
read l"#,
        ),
        config(),
    );

    let (client, mut events, _hello) = AcpClient::attach(&holder.sock, 0).await.unwrap();
    let failed = client.request("one", json!({})).await.unwrap();

    match failed {
        Err(AcpError::Protocol(message)) => {
            assert!(
                message.starts_with("agent response too large ("),
                "{message}"
            );
        }
        other => panic!("unexpected {other:?}"),
    }

    assert!(matches!(
        events.recv().await,
        Some(AcpEvent::Oversized { .. })
    ));
    client.kill();
    join(holder);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_connection_fails_pending_requests_and_ends_with_one_disconnected() {
    let dir = tempfile::tempdir().unwrap();
    let sock = fake_holder(dir.path(), |mut stream| async move {
        use tokio::io::AsyncReadExt;

        let mut buf = [0u8; 256];

        let _ = stream.read(&mut buf).await;
    })
    .await;

    let (client, mut events, _hello) = AcpClient::attach(&sock, 0).await.unwrap();
    let pending = client.request("one", json!({}));

    assert!(matches!(pending.await.unwrap(), Err(AcpError::Socket(_))));
    assert_eq!(events.recv().await, Some(AcpEvent::Disconnected));
    assert_eq!(
        events.recv().await,
        None,
        "nothing follows the terminal event"
    );
    assert!(matches!(
        client.request("again", json!({})).await.unwrap(),
        Err(AcpError::Socket(_))
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_over_the_cap_ends_the_connection() {
    let dir = tempfile::tempdir().unwrap();
    let sock = fake_holder(dir.path(), |mut stream| async move {
        use tokio::io::AsyncWriteExt;

        let chunk = vec![b'a'; 1 << 20];

        for _ in 0..70 {
            if stream.write_all(&chunk).await.is_err() {
                break;
            }
        }
    })
    .await;

    let (client, mut events, _hello) = AcpClient::attach(&sock, 0).await.unwrap();
    let pending = client.request("one", json!({}));
    let failed = pending.await.unwrap().unwrap_err();

    assert!(
        failed.to_string().contains("holder frame too large"),
        "{failed}"
    );
    assert_eq!(events.recv().await, Some(AcpEvent::Disconnected));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_holder_that_never_says_hello_times_out_quickly() {
    let dir = tempfile::tempdir().unwrap();
    let sock = dir.path().join("mute.sock");
    let listener = tokio::net::UnixListener::bind(&sock).unwrap();

    tokio::spawn(async move {
        let _held = listener.accept().await;

        tokio::time::sleep(Duration::from_secs(5)).await;
    });

    let started = std::time::Instant::now();
    let refused = AcpClient::attach_within(&sock, 0, Duration::from_millis(200)).await;

    let Err(error) = refused else {
        panic!("the attach must time out");
    };

    assert!(matches!(&error, AcpError::Timeout(limit) if *limit == Duration::from_millis(200)));
    assert_eq!(error.to_string(), "the agent did not answer within 200ms");
    assert!(started.elapsed() < Duration::from_secs(3));
}
