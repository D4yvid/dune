//! The finish prompt: the finish brief and what each specialist ended with.

use dune_proto::model::init::Specialist;
use dune_proto::model::transcript::SessionItem;
use dune_store::{StoreError, chunks};

use super::briefs;
use super::runs::{Run, name};
use crate::agents::seed;
use crate::server::SharedState;

/// The most of a specialist's last answer the finish prompt carries.
const ANSWER_CHARS: usize = 1500;

/// The finish brief, then one block per specialist: its final state, its note and its last answer.
pub(super) async fn prompt(state: &SharedState, run: &Run) -> String {
    let mut text = format!(
        "{}\n\n## Specialists' final state\n\n",
        briefs::FINISH.trim_end()
    );

    if !run.wire.note.is_empty() {
        text.push_str(&format!("Run notes: {}\n\n", run.wire.note));
    }

    if run.wire.specialists.is_empty() {
        text.push_str("No specialist ran.\n");
    }

    for specialist in &run.wire.specialists {
        text.push_str(&block(specialist, &answer_of(state, specialist).await));
    }

    text
}

fn block(specialist: &Specialist, answer: &str) -> String {
    let mut text = format!("### {}: {}\n", specialist.role, name(specialist.state));

    if !specialist.note.is_empty() {
        text.push_str(&format!("Note: {}\n", specialist.note));
    }

    if answer.is_empty() {
        text.push_str("No answer.\n\n");

        return text;
    }

    text.push_str("Last answer:\n");

    for line in answer.lines() {
        text.push_str(&format!("> {line}\n"));
    }

    text.push('\n');

    text
}

async fn answer_of(state: &SharedState, specialist: &Specialist) -> String {
    if specialist.session_id.is_empty() {
        return String::new();
    }

    let items = items_of(state, &specialist.session_id).await;
    let answer = last_answer(&items);

    match answer.char_indices().nth(ANSWER_CHARS) {
        Some((cut, _)) => format!("{} [...]", &answer[..cut]),
        None => answer,
    }
}

/// The agent's words in the last turn of the transcript.
fn last_answer(items: &[SessionItem]) -> String {
    let is_end = |item: &SessionItem| matches!(item, SessionItem::TurnEnd { .. });
    let end = items.iter().rposition(is_end).unwrap_or(items.len());
    let start = items[..end].iter().rposition(is_end).map_or(0, |at| at + 1);

    items[start..end]
        .iter()
        .filter_map(|item| match item {
            SessionItem::Agent { text } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The stored transcript of `id`; empty when it has none, or cannot be read.
async fn items_of(state: &SharedState, id: &str) -> Vec<SessionItem> {
    let wanted = id.to_owned();
    let loaded = state
        .read(
            move |reader| match chunks::load_transcript(reader, &wanted) {
                Err(StoreError::NotFound) => Ok(Vec::new()),
                other => other.map(|(items, _)| items),
            },
        )
        .await;

    match loaded.map(seed::decode) {
        Ok(Ok(items)) => items,
        _ => {
            tracing::warn!(session = %id, "cannot read a session's transcript for /init");

            Vec::new()
        }
    }
}

/// Whether the coordinator's transcript holds the finish prompt (a daemon that stopped between
/// the phase change and the prompt has not sent it).
pub(super) async fn was_prompted(state: &SharedState, coordinator: &str) -> bool {
    items_of(state, coordinator).await.iter().any(|item| {
        matches!(item, SessionItem::User { text, .. } if text.starts_with(briefs::finish_mark()))
    })
}
