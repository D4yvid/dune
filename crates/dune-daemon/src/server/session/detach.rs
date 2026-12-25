//! Commands that run off the connection's loop: detached, so a connection that goes away cannot
//! cut one in half, and always answered, a panic included.

use std::future::Future;

use dune_proto::{ErrorCode, Event};

use super::error_event;

/// Runs `command` on a task of its own and returns a future of its answer. Dropping that future
/// (the connection went away) leaves the command running to its end; a command that panics is
/// answered with an `internal` error under its `id`.
pub(super) fn detached(
    id: String,
    command: impl Future<Output = Event> + Send + 'static,
) -> impl Future<Output = Event> {
    let task = tokio::spawn(command);

    async move {
        match task.await {
            Ok(event) => event,
            Err(error) => {
                tracing::error!(%error, command_id = %id, "a command task failed");

                error_event(Some(id), ErrorCode::Internal, "internal error")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use dune_proto::{ErrorCode, Event, Reply, ResultData};

    use super::*;

    #[tokio::test]
    async fn dropping_the_answer_does_not_stop_the_command() {
        let done = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&done);
        let answer = detached("c1".to_owned(), async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            flag.store(true, Ordering::SeqCst);

            Event::Result(ResultData {
                id: "c1".to_owned(),
                reply: Reply::Ok,
            })
        });

        drop(answer);
        tokio::time::sleep(Duration::from_millis(200)).await;

        assert!(done.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn a_command_that_panics_is_answered_with_an_internal_error() {
        fn explode() -> Event {
            panic!("boom")
        }

        let answer = detached("c2".to_owned(), async { explode() }).await;

        match answer {
            Event::Error(error) => {
                assert_eq!(error.id.as_deref(), Some("c2"));
                assert_eq!(error.code, ErrorCode::Internal);
            }
            other => panic!("expected an error, got {other:?}"),
        }
    }
}
