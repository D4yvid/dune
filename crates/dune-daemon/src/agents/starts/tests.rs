//! Unit tests of the start registry.

use futures_util::FutureExt;

use super::*;

const LONG: Duration = Duration::from_secs(3600);

#[tokio::test]
async fn a_start_waits_for_the_one_before_it_and_cancels_reach_the_latest() {
    let starts = Starts::default();
    let first = starts.begin("s");
    let mut second = starts.begin("s");

    assert!(second.after_previous(LONG).now_or_never().is_none());

    // A close raised after the second began reaches the second only; a delete reaches both
    // and is not lowered.
    starts.cancel("s", Cancel::Close);

    assert_eq!(second.cancel.get(), Cancel::Close);
    assert_eq!(first.cancel.get(), Cancel::No);

    starts.cancel("s", Cancel::Delete);
    starts.cancel("s", Cancel::Close);

    assert_eq!(second.cancel.get(), Cancel::Delete);
    assert_eq!(first.cancel.get(), Cancel::Delete);

    // The first settling does not remove the second's slot.
    drop(first);

    assert!(matches!(
        second.after_previous(LONG).now_or_never(),
        Some(Ok(()))
    ));

    starts.cancel("s", Cancel::Close);

    assert_eq!(second.cancel.get(), Cancel::Delete);
    assert!(starts.raise_delete("s").is_some());

    drop(second);

    assert!(starts.raise_delete("s").is_none());
}

#[tokio::test(start_paused = true)]
async fn a_start_does_not_wait_forever_for_one_that_hangs() {
    let starts = Starts::default();
    let hung = starts.begin("s");
    let mut next = starts.begin("s");

    assert!(next.after_previous(Duration::from_secs(2)).await.is_err());

    drop(hung);
}

#[tokio::test(start_paused = true)]
async fn a_start_that_gives_up_does_not_break_the_chain() {
    let starts = Starts::default();
    let first = starts.begin("s");
    let mut second = starts.begin("s");

    assert!(second.after_previous(Duration::from_secs(2)).await.is_err());
    drop(second);

    // The first still runs: the third waits for it, and a delete still reaches it.
    let mut third = starts.begin("s");

    assert!(third.after_previous(LONG).now_or_never().is_none());
    assert!(starts.raise_delete("s").is_some());

    starts.cancel("s", Cancel::Delete);

    assert_eq!(first.cancel.get(), Cancel::Delete);

    drop(first);

    assert!(third.after_previous(LONG).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn a_start_does_not_outwait_its_cap_for_an_earlier_one_that_hangs() {
    let starts = Starts::default();
    let _hung = starts.begin("s");
    let mut second = starts.begin("s");

    assert!(second.after_previous(Duration::from_secs(2)).await.is_err());
    drop(second);

    let mut third = starts.begin("s");

    // The second settles at its cap, though the first never does.
    assert!(third.after_previous(LONG).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn a_start_begun_while_another_waits_still_pends_after_that_one_gives_up() {
    let starts = Starts::default();
    let first = starts.begin("s");
    let mut second = starts.begin("s");
    let mut third = starts.begin("s");

    assert!(second.after_previous(Duration::from_secs(2)).await.is_err());
    drop(second);

    assert!(third.after_previous(LONG).now_or_never().is_none());
    assert!(starts.raise_delete("s").is_some());
    assert_eq!(first.cancel.get(), Cancel::Delete);

    drop(first);

    assert!(third.after_previous(LONG).await.is_ok());
}
