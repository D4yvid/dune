//! What a merge that changed `.dune/packages.nix` asks of the project's package set.

use std::io;

use crate::server::SharedState;

/// What the project folder says about its package set.
#[derive(Debug)]
pub(super) enum Packages {
    Present,
    /// `NotFound`: the file is gone.
    Missing,
    /// Anything else (no permission, not a file): nothing can be told.
    Unknown(String),
}

/// Classifies the `symlink_metadata` of the package set. Only `NotFound` means it is gone.
pub(super) fn packages_state(found: io::Result<bool>) -> Packages {
    match found {
        Ok(true) => Packages::Present,
        Ok(false) => Packages::Unknown(".dune/packages.nix is not a file".to_owned()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Packages::Missing,
        Err(error) => Packages::Unknown(format!("cannot look at .dune/packages.nix: {error}")),
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Refresh {
    Build,
    /// The merge deleted the package set: its link goes.
    Remove,
    Skip(String),
}

/// Decides from the branch checked out in the project folder (`head`), the merged `base` and
/// what the folder says about its package set. The folder only shows its own branch.
pub(super) fn refresh(head: Option<&str>, base: &str, packages: &Packages) -> Refresh {
    match (head, packages) {
        (None, _) => Refresh::Skip("the project folder has no current branch".to_owned()),
        (Some(head), _) if head != base => Refresh::Skip(format!(
            "{base} is not the branch checked out in the project folder ({head})"
        )),
        (_, Packages::Unknown(reason)) => Refresh::Skip(reason.clone()),
        (_, Packages::Present) => Refresh::Build,
        (_, Packages::Missing) => Refresh::Remove,
    }
}

/// After a merge that changed `.dune/packages.nix`: rebuilds the project's package set in the
/// background, or drops its link when the merge deleted the file, and logs how it went. The
/// decision is made under the project's env lock, so it sees what an earlier action left.
pub(super) async fn refresh_after_merge(state: &SharedState, project: &str, base: &str) {
    let Some(spawner) = state.spawner.clone() else {
        return;
    };
    let Some(folder) = spawner.projects_root().map(|root| root.join(project)) else {
        return;
    };
    let (state, project, base) = (state.clone(), project.to_owned(), base.to_owned());

    tokio::spawn(async move {
        let _turn = state.env_locks.lock(&project).await;
        let head = super::worktree::current_branch(folder.clone()).await.ok();
        let file = folder.join(dune_launcher::envs::PACKAGES_FILE);
        let found = tokio::task::spawn_blocking(move || {
            std::fs::symlink_metadata(file).map(|meta| meta.is_file())
        })
        .await
        .unwrap_or_else(|error| Err(io::Error::other(error)));
        let action = refresh(head.as_deref(), &base, &packages_state(found));
        let result = match &action {
            Refresh::Build => spawner.build_env(&project, None).await.map(|path| {
                tracing::info!(project, path = %path.display(), "rebuilt the package set");
            }),
            Refresh::Remove => spawner.remove_env(&project).await.map(|()| {
                tracing::info!(project, "the package set is gone: removed its env link");
            }),
            Refresh::Skip(reason) => {
                tracing::info!(project, reason, "skipped the package set rebuild");

                Ok(())
            }
        };

        if let Err(error) = result {
            tracing::warn!(project, %error, "cannot refresh the package set");
        }
    });
}
