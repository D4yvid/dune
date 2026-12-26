//! The spawner doubles' shared forwarding.

/// The `Spawner` methods but `spawn_holder` and the worktree calls that go straight to
/// `self.inner`.
macro_rules! forward_base {
    () => {
        fn create_project<'a>(
            &'a self,
            name: &'a str,
        ) -> dune_daemon::agents::SpawnFuture<'a, std::path::PathBuf> {
            self.inner.create_project(name)
        }
        fn clone_project<'a>(
            &'a self,
            name: &'a str,
            url: &'a str,
        ) -> dune_daemon::agents::SpawnFuture<'a, std::path::PathBuf> {
            self.inner.clone_project(name, url)
        }
        fn import_project<'a>(
            &'a self,
            path: &'a std::path::Path,
        ) -> dune_daemon::agents::SpawnFuture<'a, std::path::PathBuf> {
            self.inner.import_project(path)
        }
        fn kill_holder<'a>(&'a self, session: &'a str) -> dune_daemon::agents::SpawnFuture<'a, ()> {
            self.inner.kill_holder(session)
        }
        fn projects_root(&self) -> Option<&std::path::Path> {
            self.inner.projects_root()
        }
    };
}

/// The `Spawner` methods but `spawn_holder` that go straight to `self.inner`.
macro_rules! forward_rest {
    () => {
        forward_base!();
        fn create_worktree<'a>(
            &'a self,
            project: &'a str,
            session: &'a str,
            base: &'a str,
        ) -> dune_daemon::agents::SpawnFuture<'a, dune_daemon::agents::WorktreeHandle> {
            self.inner.create_worktree(project, session, base)
        }
        fn merge_worktree<'a>(
            &'a self,
            project: &'a str,
            session: &'a str,
            base: &'a str,
            into: Option<&'a str>,
        ) -> dune_daemon::agents::SpawnFuture<'a, dune_daemon::agents::MergeOutcome> {
            self.inner.merge_worktree(project, session, base, into)
        }
    };
}

/// `close_session` and `delete_session`, straight to `self.inner`.
macro_rules! forward_close {
    () => {
        fn close_session<'a>(
            &'a self,
            session: &'a str,
        ) -> dune_daemon::agents::SpawnFuture<'a, ()> {
            self.inner.close_session(session)
        }

        fn delete_session<'a>(
            &'a self,
            session: &'a str,
            project: Option<&'a str>,
            base: Option<&'a str>,
        ) -> dune_daemon::agents::SpawnFuture<'a, bool> {
            self.inner.delete_session(session, project, base)
        }
    };
}
