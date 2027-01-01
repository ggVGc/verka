//! Durable Styra state. Clone a Store to share its backend with interaction
//! threads. Paths in protocol values are logical keys for the selected backend.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use styra_protocol::{self as protocol, agent, event};

mod actions;
mod backend;
mod checkout;
mod journal;
mod lock;
mod paths;
mod quota;
mod records;
mod roster;
mod workspace;

pub use actions::ActionLog;
pub use backend::Backend;
pub use checkout::{within, Checkout};
pub use journal::{
    name_from_message, normalize_session_name, now_ms, resolve_auto_commit, Journal, Lineage,
    Lineages, ReplayedJournal, Snapshot, SnapshotMoment, SnapshotState, TurnSnapshots,
};
pub use paths::{default_standalone_store, default_store};
pub use quota::{Observed, QuotaLog, WindowReset};
pub use records::{IntegrationProgress, Retarget};
pub use roster::{Roster, Row as RosterRow};

#[derive(Clone)]
pub struct Store {
    root: PathBuf,
    backend: Arc<dyn Backend>,
}

impl Store {
    pub fn filesystem(root: impl AsRef<Path>) -> Self {
        Self::new(root.as_ref(), Arc::new(backend::Filesystem { _lock: None }))
    }

    /// Exclusively own a standalone store until the last handle is dropped.
    pub fn standalone(root: &Path) -> anyhow::Result<Self> {
        let lock = lock::lock_standalone_store(root)?;
        Ok(Self::new(
            root,
            Arc::new(backend::Filesystem { _lock: Some(lock) }),
        ))
    }

    /// Use a caller-supplied backend. The root is a logical namespace and
    /// does not have to exist on disk.
    pub fn new(root: impl Into<PathBuf>, backend: Arc<dyn Backend>) -> Self {
        Self {
            root: root.into(),
            backend,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn replace(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        let temp = path.with_file_name(format!(".{}.tmp", uuid::Uuid::new_v4()));
        let result = self
            .backend
            .write(&temp, bytes)
            .and_then(|_| self.backend.rename(&temp, path));
        if result.is_err() {
            let _ = self.backend.remove_file(&temp);
        }
        result
    }
}

#[cfg(test)]
#[path = "../../test_names.rs"]
mod test_names;
