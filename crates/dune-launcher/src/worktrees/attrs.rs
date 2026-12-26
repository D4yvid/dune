//! The attributes of a commit a checkout writes: its `.gitattributes` blobs, read with
//! `diff-tree` and `cat-file`, which run no driver. The checkout then reads its attributes from
//! that commit (`GIT_ATTR_SOURCE`), so eol, encoding and `ident` conversions apply, while every driver
//! those blobs name is turned off.

use super::guard::{Attrs, GIT_LIMIT, Git, words};
use super::parse::{Drivers, attribute_blobs, driver_names};
use crate::sandboxed::{Failure, STDOUT_BYTES};

/// The most `.gitattributes` files a commit may have.
const MAX_FILES: usize = 1000;

impl Git<'_> {
    /// The attributes of `commit` (an object id).
    pub async fn tree_attrs(&self, commit: &str) -> Result<Attrs, Failure> {
        let listed = self
            .ok(
                words(&[
                    "diff-tree",
                    "-r",
                    "-z",
                    "--raw",
                    "--no-renames",
                    &self.empty().tree,
                    commit,
                    "--",
                    "*.gitattributes",
                ]),
                GIT_LIMIT,
            )
            .await?;

        let blobs = attribute_blobs(&listed.stdout);

        if listed.stdout.len() >= STDOUT_BYTES || blobs.len() > MAX_FILES {
            return Err(Failure::failed(format!(
                "{commit} has more .gitattributes files than dune reads"
            )));
        }

        let mut drivers = Drivers::default();

        for blob in blobs {
            let text = self
                .ok(words(&["cat-file", "blob", &blob]), GIT_LIMIT)
                .await?;

            if text.stdout.len() >= STDOUT_BYTES {
                return Err(Failure::failed(format!(
                    "the .gitattributes {blob} is too long"
                )));
            }

            drivers.extend(driver_names(&text.stdout).map_err(Failure::failed)?);
        }

        Ok(Attrs {
            tree: commit.to_owned(),
            drivers,
        })
    }
}
