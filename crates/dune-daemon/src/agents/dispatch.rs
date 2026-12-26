//! Routing a session task's inputs: commands, results of its own work, and timers.

use dune_acp::client::AcpEvent;

use super::report::page;
use super::session::{Actor, Flow, Inner, Input, Op};
use crate::server::SharedState;

impl Actor {
    pub(super) async fn step(&mut self, app: &SharedState, input: Input) -> Flow {
        match input {
            Input::Op(None) => Flow::Exit,
            Input::Op(Some(op)) => self.on_op(app, op).await,
            Input::Event(event) => {
                let event = event.unwrap_or(AcpEvent::Disconnected);

                self.on_event(app, event).await
            }
            Input::Inner(Some(Inner::Connected { generation, result })) => {
                self.on_connected(app, generation, result).await
            }
            Input::Inner(Some(Inner::Waiting { generation })) => {
                self.on_waiting(app, generation).await;

                Flow::Stay
            }
            Input::Inner(Some(Inner::TurnDone { turn, result })) => {
                self.on_turn_done(app, turn, result).await
            }
            Input::Inner(Some(Inner::Steered {
                index,
                text,
                result,
            })) => {
                self.on_steered(app, index, text, result).await;

                Flow::Stay
            }
            Input::Inner(Some(Inner::Reattached {
                generation,
                lost,
                result,
            })) => self.on_reattached(app, generation, lost, result).await,
            // The task holds a sender itself, so this channel never ends.
            Input::Inner(None) => Flow::Stay,
            timer => self.on_timer(app, timer).await,
        }
    }

    async fn on_timer(&mut self, app: &SharedState, timer: Input) -> Flow {
        match timer {
            Input::Save => {
                self.save(app, false).await;

                Flow::Stay
            }
            Input::Flush => {
                self.flush(app);

                Flow::Stay
            }
            Input::CloseTimeout => {
                tracing::warn!(session = %self.row.id, "the agent did not exit after the kill");

                // The close stops the holder through the spawner.
                self.finish_close(app).await
            }
            Input::CancelTimeout => {
                self.on_cancel_timeout(app).await;

                Flow::Stay
            }
            Input::Reclaim => {
                self.reclaim(app).await;

                Flow::Stay
            }
            // The next command loads the session from the store again; a failed save keeps the
            // task, which retries it.
            Input::Evict if self.save(app, true).await => Flow::Exit,
            _ => Flow::Stay,
        }
    }

    async fn on_op(&mut self, app: &SharedState, op: Op) -> Flow {
        match op {
            Op::Prompt { text, reply } => self.on_prompt(app, text, reply).await,
            Op::Steer { text, reply } => self.on_steer(app, text, reply).await,
            Op::Save { reply } => {
                self.flush(app);
                // Not forced: a save mid-line would store items ahead of the replay point.
                self.save(app, false).await;

                let _ = reply.send(Ok(dune_proto::Reply::Ok));
            }
            Op::Stop { reply } => {
                self.on_stop(app).await;

                let _ = reply.send(Ok(dune_proto::Reply::Ok));
            }
            Op::Answer {
                request_id,
                option_id,
                reply,
            } => {
                let answered = self.answer(app, &request_id, &option_id).await;

                let _ = reply.send(answered);
            }
            Op::Close { reply, join } => return self.on_close(app, reply, join).await,
            Op::Transcript { from, limit, reply } => {
                let _ = reply.send(Ok(page(&self.transcript.items, from, limit)));
            }
            Op::Sleep { until } => self.on_sleep(app, until).await,
            Op::Wake => self.on_wake(app).await,
        }

        Flow::Stay
    }
}
