//! Durable records for operations that can outlive a server process.

use crate::{
    protocol::{EditReport, RebaseStatus},
    Store,
};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

#[derive(serde::Serialize, serde::Deserialize)]
pub struct IntegrationProgress {
    pub message: String,
    pub commit: Option<String>,
    #[serde(default)]
    pub temporary_source: Option<PathBuf>,
    #[serde(default)]
    pub result: Option<crate::protocol::IntegrationResult>,
    #[serde(default)]
    pub branch_commit: Option<String>,
    /// The branch `commit` landed on, for listings to name — see
    /// the session summary.
    #[serde(default)]
    pub branch: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Retarget {
    pub branch: String,
    pub upstream: String,
}

impl Store {
    fn read_record<T: serde::de::DeserializeOwned>(&self, path: &Path) -> Result<T> {
        serde_json::from_slice(
            &self
                .backend
                .read(path)
                .with_context(|| format!("reading {}", path.display()))?,
        )
        .with_context(|| format!("parsing {}", path.display()))
    }

    fn optional_record<T: serde::de::DeserializeOwned>(&self, path: &Path) -> Result<Option<T>> {
        match self.backend.read(path) {
            Ok(bytes) => Ok(Some(
                serde_json::from_slice(&bytes)
                    .with_context(|| format!("parsing {}", path.display()))?,
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    fn write_record(&self, path: &Path, value: &impl serde::Serialize) -> Result<()> {
        self.replace(path, &serde_json::to_vec(value)?)
            .with_context(|| format!("publishing {}", path.display()))
    }

    pub fn edit_report(&self, session: &Path) -> Result<Option<EditReport>> {
        self.optional_record(&session.join("edit-report.json"))
    }

    pub fn store_edit_report(&self, session: &Path, value: &EditReport) -> Result<()> {
        self.write_record(&session.join("edit-report.json"), value)
    }

    pub fn integration_progress(&self, session: &Path) -> Result<Option<IntegrationProgress>> {
        self.optional_record(&session.join(crate::journal::INTEGRATION_FILE))
    }

    pub fn store_integration_progress(
        &self,
        session: &Path,
        value: &IntegrationProgress,
    ) -> Result<()> {
        self.write_record(&session.join(crate::journal::INTEGRATION_FILE), value)
    }

    pub fn rebase_status(&self, session: &Path) -> Result<RebaseStatus> {
        self.read_record(&session.join("rebase.json"))
    }

    pub fn store_rebase_status(&self, session: &Path, value: &RebaseStatus) -> Result<()> {
        self.write_record(&session.join("rebase.json"), value)
    }

    pub fn retarget(&self, session: &Path) -> Result<Option<Retarget>> {
        self.optional_record(&session.join("retarget.json"))
    }

    pub fn store_retarget(&self, session: &Path, value: &Retarget) -> Result<()> {
        self.write_record(&session.join("retarget.json"), value)
    }

    pub fn clear_retarget(&self, session: &Path) -> Result<()> {
        match self.backend.remove_file(&session.join("retarget.json")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result.map_err(Into::into),
        }
    }
}
