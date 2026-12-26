//! The spawner doubles' shared forwarding.

/// The `Spawner` methods but `spawn_holder` that go straight to `self.inner`.
macro_rules! forward_rest {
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
        fn close_session<'a>(
            &'a self,
            session: &'a str,
        ) -> dune_daemon::agents::SpawnFuture<'a, ()> {
            self.inner.close_session(session)
        }
        fn projects_root(&self) -> Option<&std::path::Path> {
            self.inner.projects_root()
        }
    };
}
