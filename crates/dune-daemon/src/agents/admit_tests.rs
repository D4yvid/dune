//! The delete mark and task creation: the check and the insertion are one step.

use dune_proto::ErrorCode;
use tokio::sync::mpsc;

use super::manager::{Ops, SessionManager, SessionTimings};

fn task() -> Ops {
    mpsc::unbounded_channel().0
}

#[test]
fn a_marked_session_gets_no_new_task_and_the_deleting_close_still_can() {
    let manager = SessionManager::new(SessionTimings::default());
    let mark = manager.begin_delete("s_1").unwrap();

    // A prompt that passed the check before the mark reaches this point after it.
    let refused = manager
        .admit("s_1", false, |_| unreachable!("a task was started"))
        .unwrap_err();

    assert_eq!(refused.code(), ErrorCode::Conflict);
    assert_eq!(refused.message(), "the session is being deleted");
    assert!(manager.lookup("s_1").is_none());

    assert!(manager.admit("s_1", true, |_| task()).is_ok());
    assert!(manager.lookup("s_1").is_some());

    drop(mark);

    assert!(manager.admit("s_2", false, |_| task()).is_ok());
}

#[test]
fn a_task_made_before_the_mark_is_there_for_the_delete_to_close() {
    let manager = SessionManager::new(SessionTimings::default());

    assert!(manager.admit("s_1", false, |_| task()).is_ok());

    let _mark = manager.begin_delete("s_1").unwrap();

    assert!(manager.lookup("s_1").is_some());
    assert!(manager.begin_delete("s_1").is_none());
}
