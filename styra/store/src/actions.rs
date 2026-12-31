//! Durable action auditing.
//!
//! One store-wide ledger avoids copying workspace changes into many journals.
//! Each invocation records the affected Sessions at the time it runs. The
//! interaction endpoint selects their records, including starts whose Session
//! was only known once creation finished. Resuming keeps the same Session id.

use crate::protocol::{Action, ActionOrigin, ActionRecord, ActionStatus};
use crate::Store;
use anyhow::{Context, Result};
use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::sync::Mutex;

pub struct ActionLog {
    store: Store,
    path: PathBuf,
    writer: Mutex<()>,
}

impl ActionLog {
    pub fn new(store: &Store) -> Self {
        Self {
            store: store.clone(),
            path: store.root.join("actions.jsonl"),
            writer: Mutex::new(()),
        }
    }

    fn append(&self, record: &ActionRecord) -> Result<()> {
        let _writer = self.writer.lock().expect("action log lock poisoned");
        self.store
            .backend
            .create_dir_all(self.path.parent().expect("action log has a parent"))?;
        let mut line = serde_json::to_vec(record)?;
        line.push(b'\n');
        self.store
            .backend
            .append_record(&self.path, &line)
            .context("persisting action log")
    }

    /// Persist intent before executing a mutation. Failure prevents execution.
    pub fn start(
        &self,
        action: Action,
        origin: ActionOrigin,
        sessions: Vec<String>,
    ) -> Result<ActionRecord> {
        let record = ActionRecord {
            id: uuid::Uuid::new_v4().to_string(),
            at_ms: crate::journal::now_ms(),
            sessions,
            action,
            origin,
            status: ActionStatus::Started,
            detail: None,
        };
        self.append(&record)?;
        Ok(record)
    }

    pub fn finish(
        &self,
        mut record: ActionRecord,
        status: ActionStatus,
        detail: Option<String>,
        sessions: Vec<String>,
    ) -> Result<()> {
        record.at_ms = crate::journal::now_ms();
        record.status = status;
        record.detail = detail;
        record.sessions.extend(sessions);
        record.sessions.sort();
        record.sessions.dedup();
        self.append(&record)
    }

    pub fn for_session(&self, session: &str) -> Result<Vec<ActionRecord>> {
        // Also serialize with append: a reader must not see a partial line.
        let _writer = self.writer.lock().expect("action log lock poisoned");
        let file = match self.store.backend.open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error).context("reading action log"),
        };
        let mut reader = BufReader::new(file);
        let mut records: Vec<ActionRecord> = Vec::new();
        let mut line = Vec::new();
        while reader.read_until(b'\n', &mut line)? != 0 {
            // A crash may leave a partially written final record. Only newline
            // terminated records were committed; append repairs this tail.
            if line.last() != Some(&b'\n') {
                break;
            }
            records.push(serde_json::from_slice(&line).context("parsing action log record")?);
            line.clear();
        }
        let ids: HashSet<&str> = records
            .iter()
            .filter(|record| record.sessions.iter().any(|id| id == session))
            .map(|record| record.id.as_str())
            .collect();
        let selected = records
            .iter()
            .filter(|record| ids.contains(record.id.as_str()))
            .cloned()
            .collect();
        Ok(selected)
    }
}

#[cfg(test)]
mod tests;
