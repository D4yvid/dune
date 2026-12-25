//! The looping script of live events fixtures mode publishes.

use std::time::Duration;

use dune_proto::Event;
use dune_proto::model::channel::{Message, MessagePart};
use dune_proto::model::machine::MachineUsage;
use dune_proto::model::team::AgentStatus;
use dune_proto::model::work_item::WorkItemState;
use tokio::task::JoinHandle;
use tokio::time::{Instant, MissedTickBehavior, interval_at};

use super::Fixtures;
use crate::hub::{Hub, now_ms};

const AUTHORS: [&str; 4] = ["Mark", "Leo", "Owen", "Hugo"];
const OBSERVERS: [&str; 4] = ["CEO", "CTO", "Saul", "John"];
const CYCLE: [WorkItemState; 4] = [
    WorkItemState::Ready,
    WorkItemState::InProgress,
    WorkItemState::Review,
    WorkItemState::Done,
];
const CYCLED_ITEM: &str = "wi-003";
const REPLIES: [&str; 3] = [
    "Harness builds, running the first corpus now.",
    "The Keystore change compiles on both targets.",
    "Pushed the worktree, waiting for the build slot.",
];

/// Publishes a looping sequence of live events every `tick`; the task ends
/// when the returned handle is aborted.
pub fn spawn_script(hub: Hub, fixtures: Fixtures, tick: Duration) -> JoinHandle<()> {
    tokio::spawn(async move {
        let tick = tick.max(Duration::from_millis(1));
        let mut timer = interval_at(Instant::now() + tick, tick);

        timer.set_missed_tick_behavior(MissedTickBehavior::Delay);

        for n in 1..=u64::MAX {
            timer.tick().await;

            for event in events_for_tick(&fixtures, n) {
                if hub.publish(event).is_err() {
                    tracing::warn!("fixtures script stopped: hub sequence exhausted");

                    return;
                }
            }
        }
    })
}

/// Small deterministic jitter in `-4.0..=4.0`, different per `salt`.
fn jitter(n: u64, salt: u64) -> f32 {
    let step = u8::try_from((n * 7 + salt * 13) % 9).unwrap_or(0);

    f32::from(step) - 4.0
}

fn clamp(value: f32) -> f32 {
    value.clamp(0.0, 100.0)
}

fn machine_event(fixtures: &Fixtures, id: &str, n: u64, salt: u64) -> Option<Event> {
    let mut machine = fixtures.machine(id)?.clone();
    let base = machine.usage?;

    machine.usage = Some(MachineUsage {
        cpu_pct: clamp(base.cpu_pct + jitter(n, salt) * 2.0),
        mem_pct: clamp(base.mem_pct + jitter(n, salt + 1)),
        disk_pct: base.disk_pct,
    });

    Some(Event::MachineUpdated(machine))
}

fn leo_event(fixtures: &Fixtures, n: u64) -> Option<Event> {
    let mut leo = fixtures.agent("Leo")?.clone();

    leo.status = AgentStatus::Working;
    leo.activity = Some(format!("fuzz {}/12", 3 + n % 10));

    Some(Event::AgentUpdated(leo))
}

fn work_item_event(fixtures: &Fixtures, n: u64) -> Option<Event> {
    let mut item = fixtures.work_item(CYCLED_ITEM)?.clone();
    // Start from the state after the item's own, so the first event is a change.
    let index = usize::try_from(n % 4).unwrap_or(0);

    item.state = CYCLE.get(index).copied().unwrap_or(WorkItemState::Ready);

    Some(Event::WorkItemUpdated(item))
}

fn message_events(fixtures: &Fixtures, n: u64) -> Vec<Event> {
    let round = n / 5;
    let pick = |list: &[&'static str], offset: u64| {
        let index = usize::try_from(round + offset).unwrap_or(0) % list.len();

        list.get(index).copied().unwrap_or("Mark")
    };

    let number = fixtures.next_message_number() + usize::try_from(round - 1).unwrap_or(0);
    let id = format!("msg-{number:03}");
    let text = pick(&REPLIES, 0);
    let message = Message {
        id: id.clone(),
        thread_id: fixtures.wa_thread_id().to_owned(),
        author: pick(&AUTHORS, 0).to_owned(),
        at: now_ms(),
        parts: vec![MessagePart::Text {
            text: text.to_owned(),
        }],
        seen_by: Vec::new(),
    };

    fixtures.record(message.clone());

    let seen = |agent: &str| Event::MessageSeen {
        message_id: id.clone(),
        agent: agent.to_owned(),
    };

    vec![
        Event::MessagePosted(message),
        seen(pick(&OBSERVERS, 0)),
        seen(pick(&OBSERVERS, 1)),
    ]
}

/// The events of tick `n`, counted from 1.
fn events_for_tick(fixtures: &Fixtures, n: u64) -> Vec<Event> {
    let mut events: Vec<Event> = [("build-box", 0), ("devbox", 2)]
        .into_iter()
        .filter_map(|(id, salt)| machine_event(fixtures, id, n, salt))
        .collect();

    events.extend(leo_event(fixtures, n));
    events.extend(work_item_event(fixtures, n));

    if n.is_multiple_of(5) {
        events.extend(message_events(fixtures, n));
    }

    events
}
