//! Why a start is cancelled, shared between a session task and its connect.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

/// Why a start is cancelled, as the closing session task tells its connect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cancel {
    No,
    /// The session is being closed: the holder and its session dir go, the scratch dir stays.
    Close,
    /// The session is being deleted: everything the start made goes.
    Delete,
}

impl Cancel {
    fn code(self) -> u8 {
        match self {
            Self::No => 0,
            Self::Close => 1,
            Self::Delete => 2,
        }
    }

    fn of(code: u8) -> Self {
        match code {
            0 => Self::No,
            1 => Self::Close,
            _ => Self::Delete,
        }
    }
}

/// The cancel state shared between a session task and its connect.
#[derive(Clone, Debug, Default)]
pub(super) struct CancelFlag(Arc<AtomicU8>);

impl CancelFlag {
    /// Raises the state (a delete is never lowered to a close); returns what it was.
    pub fn raise(&self, cancel: Cancel) -> Cancel {
        Cancel::of(self.0.fetch_max(cancel.code(), Ordering::SeqCst))
    }

    /// Sets `to` only while the state is still `from`.
    pub fn replace(&self, from: Cancel, to: Cancel) {
        let _ = self
            .0
            .compare_exchange(from.code(), to.code(), Ordering::SeqCst, Ordering::SeqCst);
    }

    pub fn get(&self) -> Cancel {
        Cancel::of(self.0.load(Ordering::SeqCst))
    }
}
