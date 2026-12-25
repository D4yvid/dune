//! The holders the direct spawner started, by session, and their reaping: a holder leaves the
//! map before it is reaped, and is signalled only under the map's lock, so a kill never reaches a
//! process group id that was freed and reused.

use std::collections::HashMap;
use std::future::Future;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use dune_acp::process::{kill_group, wait_exited_without_reaping};

/// Holder pids by session; a holder's pid is also its process group id.
#[derive(Clone, Debug, Default)]
pub struct HolderPids(Arc<Mutex<HashMap<String, u32>>>);

impl HolderPids {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, u32>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn insert(&self, session: &str, pid: u32) {
        self.lock().insert(session.to_owned(), pid);
    }

    /// SIGKILLs the holder group of `session`, under the lock; `false` when none is listed.
    pub fn kill(&self, session: &str) -> io::Result<bool> {
        let pids = self.lock();
        let Some(&pid) = pids.get(session) else {
            return Ok(false);
        };

        kill_group(pid)?;

        Ok(true)
    }

    /// Forgets `session` if `pid` is still its holder.
    pub fn forget(&self, session: &str, pid: u32) {
        let mut pids = self.lock();

        if pids.get(session) == Some(&pid) {
            pids.remove(session);
        }
    }
}

/// Waits until the child `pid` has exited, runs `forget` while it is still an unreaped zombie
/// (so its group id cannot be reused yet), then runs `reap`.
pub async fn reap_after_forgetting<T>(
    pid: u32,
    forget: impl FnOnce(),
    reap: impl Future<Output = T>,
) -> T {
    // A thread of its own, not the blocking pool: a runtime that shuts down waits for the
    // blocking pool, and a holder may outlive the runtime that started it.
    let (sender, exited) = tokio::sync::oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("holder-wait".to_owned())
        .spawn(move || {
            let _ = sender.send(wait_exited_without_reaping(pid));
        });

    if spawned.is_err() || !matches!(exited.await, Ok(Ok(()))) {
        tracing::warn!(pid, "cannot wait for a holder without reaping it");
    }

    forget();
    reap.await
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::CommandExt;

    use super::*;

    fn zombie(pid: u32) -> bool {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();

        stat.rsplit_once(") ")
            .is_some_and(|(_, rest)| rest.starts_with('Z'))
    }

    #[tokio::test]
    async fn a_holder_is_forgotten_while_it_is_still_unreaped() {
        let mut child = tokio::process::Command::new("true")
            .process_group(0)
            .spawn()
            .unwrap();
        let pid = child.id().unwrap();
        let seen = Arc::new(Mutex::new(None));
        let record = Arc::clone(&seen);

        let status = reap_after_forgetting(
            pid,
            move || *record.lock().unwrap() = Some(zombie(pid)),
            child.wait(),
        )
        .await
        .unwrap();

        assert!(status.success());
        assert_eq!(
            *seen.lock().unwrap(),
            Some(true),
            "forgotten before the reap"
        );
        assert!(!zombie(pid));
    }

    #[test]
    fn only_a_listed_holder_is_killed() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .process_group(0)
            .spawn()
            .unwrap();
        let pids = HolderPids::default();

        pids.insert("s_1", child.id());

        assert!(!pids.kill("s_2").unwrap());
        assert!(pids.kill("s_1").unwrap());
        assert!(!child.wait().unwrap().success());

        pids.forget("s_1", child.id());

        assert!(!pids.kill("s_1").unwrap());
    }
}
