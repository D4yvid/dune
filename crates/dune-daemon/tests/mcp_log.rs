//! A refused MCP connection leaves no token in the daemon log. This file holds the only test
//! that installs a global log subscriber.
#![allow(clippy::unwrap_used)]

mod support;

use std::io::Write;
use std::sync::{Arc, Mutex};

use support::mcp_env::Wire;
use support::sessions_env::env;
use tracing_subscriber::fmt::MakeWriter;

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);

        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Captured {
    type Writer = Captured;

    fn make_writer(&'a self) -> Captured {
        self.clone()
    }
}

#[tokio::test]
async fn the_log_of_a_refused_connection_does_not_hold_the_token() {
    let log = Captured::default();

    tracing::subscriber::set_global_default(
        tracing_subscriber::fmt()
            .with_writer(log.clone())
            .with_max_level(tracing::Level::TRACE)
            .finish(),
    )
    .unwrap();

    let env = env().await;
    let token = "s3cret-token-0123456789abcdef";
    let mut wire = Wire::connect(&env.server.mcp_socket).await;

    assert_eq!(wire.hello(token).await["error"], "forbidden");
    assert!(wire.read().await.is_none());

    let written = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();

    assert!(
        written.contains("an MCP connection was refused"),
        "the refusal is logged: {written}"
    );
    assert!(!written.contains(token), "the token is in the log");
    assert!(
        !written.contains(&dune_daemon::mcp::token::token_hash(token)),
        "the token's hash is in the log"
    );
}
