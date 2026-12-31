use crate::protocol::BranchPoint;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
const BRANCH_PREFIX: &str = "styra";
/// The checkout and branch one Session was given, as the Session records it.
///
/// Until this was stored, the pairing lived only in the name of a directory:
/// a Session found its checkout by scanning for the one whose name ends with
/// its id. That works until something renames it, and it makes every caller
/// that wants the branch reconstruct it from a path. Stored with the Session,
/// the pairing is a fact the Session states rather than one the filesystem
/// happens to still imply.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checkout {
    /// The root of the checkout, on the host; the Session works in
    /// [`Self::directory`]. `None` once the checkout has been cleaned up — see `Worktrees::remove` — which leaves the Session with
    /// its branch and no directory: the work is committed on the branch, and
    /// the next launch checks it out again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    /// The part of the checkout the Session works in: where its Workspace lies
    /// below the root of the repository. `None` for a Workspace at that root.
    ///
    /// Used for replay. Launches resolve this again from the current Workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subdirectory: Option<PathBuf>,
    /// The branch checked out there, as `git branch` shows it.
    pub branch: String,
    /// Where the branch was made from, read when Styra made it. `None` for a
    /// checkout recorded before this was, and for one whose repository had no
    /// commit yet to start from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branched_from: Option<BranchPoint>,
}

impl Checkout {
    /// What the checkout at `path` is, for a path this module named.
    ///
    /// The branch is not read back from Git: the name on disk and the branch
    /// are written from the same string by `Worktrees::checkout`, so the
    /// directory is the record. Deriving it is what lets a Session stored
    /// before this field existed be described without its checkout being
    /// touched.
    pub fn at(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self {
            branch: format!("{BRANCH_PREFIX}/{name}"),
            path: Some(path),
            subdirectory: None,
            branched_from: None,
        }
    }

    /// The directory the Session works in, on the host: the Workspace's place
    /// in the checkout. `None` once the checkout has been cleaned up.
    pub fn directory(&self) -> Option<PathBuf> {
        self.path
            .as_deref()
            .map(|path| within(path, self.subdirectory.as_deref()))
    }

    /// [`Self::directory`], made ready to be mounted writable.
    ///
    /// The branch may not have the subdirectory: it can start before the
    /// project was added, or the project may not be committed yet. It is then
    /// created empty, which Git does not see. A branch may also have a symbolic
    /// link there, and following one out of the checkout would grant the agent
    /// a directory nobody chose, so that is refused.
    pub fn prepare_directory(&self) -> Result<PathBuf> {
        let root = self
            .path
            .as_deref()
            .context("the checkout has been removed")?;
        let Some(subdirectory) = self.subdirectory.as_deref() else {
            return Ok(root.to_path_buf());
        };
        let canonical = root
            .canonicalize()
            .with_context(|| format!("checkout {} must exist", root.display()))?;
        let mut directory = root.to_path_buf();
        let mut expected = canonical;
        for component in subdirectory.components() {
            directory.push(component);
            expected.push(component);
            if directory.symlink_metadata().is_err() {
                std::fs::create_dir(&directory)
                    .with_context(|| format!("creating {}", directory.display()))?;
            }
            anyhow::ensure!(
                directory.is_dir() && directory.canonicalize()? == expected,
                "{} is not a directory of the checkout itself",
                directory.display()
            );
        }
        Ok(directory)
    }

    /// Where to run a Git command that rewrites the working tree at `root`.
    ///
    /// Git removes a directory it has emptied, and a rebase onto a branch
    /// without the subdirectory empties it before filling it again. A running
    /// sandbox would be left mounting the removed one. Git never removes the
    /// directory it was started in, so it is started there.
    pub fn rewrite_directory(&self, root: &Path) -> PathBuf {
        let directory = within(root, self.subdirectory.as_deref());
        match (directory.canonicalize(), root.canonicalize()) {
            (Ok(real), Ok(real_root))
                if real.is_dir() && real == within(&real_root, self.subdirectory.as_deref()) =>
            {
                directory
            }
            _ => root.to_path_buf(),
        }
    }

    /// The same checkout with its directory gone: what a Session records once
    /// its worktree has been cleaned up.
    pub fn without_worktree(&self) -> Self {
        Self {
            path: None,
            ..self.clone()
        }
    }

    /// The same checkout working in `path`: what a Session records once its
    /// branch has been checked out again, or once it shares this checkout.
    pub fn with_worktree(&self, path: PathBuf) -> Self {
        Self {
            path: Some(path),
            ..self.clone()
        }
    }

    /// How this checkout reads in a message: the directory it works in, or the
    /// branch alone once there is no directory left to name.
    pub fn describe(&self) -> String {
        match &self.path {
            Some(path) => path.display().to_string(),
            None => format!("branch {}", self.branch),
        }
    }
}

/// `subdirectory` of `root`, or `root` itself without one.
pub fn within(root: &Path, subdirectory: Option<&Path>) -> PathBuf {
    match subdirectory {
        Some(subdirectory) => root.join(subdirectory),
        None => root.to_path_buf(),
    }
}
