//! Exercise the same Store and server dispatch as a daemon without creating
//! any store files. Only the workspace host directory needs to exist.
use super::*;
use std::io::{self, Cursor, Read};
use std::time::SystemTime;
use styra_store::Backend;

#[derive(Default)]
struct Memory {
    dirs: Mutex<HashSet<PathBuf>>,
    files: Mutex<HashMap<PathBuf, Buffer>>,
}

#[derive(Default, Clone)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Backend for Memory {
    fn open(&self, path: &Path) -> io::Result<Box<dyn Read>> {
        let files = self.files.lock().unwrap();
        let data = files
            .get(path)
            .ok_or(io::ErrorKind::NotFound)?
            .0
            .lock()
            .unwrap()
            .clone();
        Ok(Box::new(Cursor::new(data)))
    }
    fn journal(&self, path: &Path, create: bool) -> io::Result<Box<dyn Write + Send>> {
        let mut files = self.files.lock().unwrap();
        if create {
            files.insert(path.into(), Buffer::default());
        }
        Ok(Box::new(
            files.get(path).ok_or(io::ErrorKind::NotFound)?.clone(),
        ))
    }
    fn write(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        self.journal(path, true)?.write_all(data)
    }
    fn write_synced(&self, path: &Path, data: &[u8], append: bool) -> io::Result<()> {
        if append {
            self.append_record(path, data)
        } else {
            self.write(path, data)
        }
    }
    fn append_record(&self, path: &Path, line: &[u8]) -> io::Result<()> {
        self.files
            .lock()
            .unwrap()
            .entry(path.into())
            .or_default()
            .write_all(line)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let mut files = self.files.lock().unwrap();
        let file = files.remove(from).ok_or(io::ErrorKind::NotFound)?;
        files.insert(to.into(), file);
        Ok(())
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.files
            .lock()
            .unwrap()
            .remove(path)
            .ok_or(io::ErrorKind::NotFound)?;
        Ok(())
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.dirs
            .lock()
            .unwrap()
            .extend(path.ancestors().map(Path::to_owned));
        Ok(())
    }
    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.dirs.lock().unwrap().remove(path);
        Ok(())
    }
    fn directories(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
        Ok(self
            .dirs
            .lock()
            .unwrap()
            .iter()
            .filter(|dir| dir.parent() == Some(path))
            .cloned()
            .collect())
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.dirs.lock().unwrap().contains(path)
    }
    fn exists(&self, path: &Path) -> bool {
        self.is_dir(path) || self.files.lock().unwrap().contains_key(path)
    }
    fn modified(&self, _: &Path) -> io::Result<SystemTime> {
        Ok(SystemTime::UNIX_EPOCH)
    }
}

#[test]
fn server_reopens_workspaces_history_and_audit_records_without_a_store_directory() -> Result<()> {
    let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let backend = Arc::new(Memory::default());
    let start = || {
        ServerState::with_store(
            Arc::new(crate::git::FakeGit::new()),
            Store::new(&root, backend.clone()),
        )
    };
    let state = start();
    let host = std::env::current_dir()?;
    let Response::WorkspaceCreated(workspace) =
        state.handle(Request::CreateWorkspace(CreateWorkspace {
            host_path: host.clone(),
            name: None,
            git_repository: None,
        }))?
    else {
        panic!("expected a workspace")
    };
    let selection = Selection::new(crate::agent::Provider::Codex);
    let profile = crate::agent::resolve_profile(&selection, &workspace_layout(&host))?;
    let (mut journal, id) =
        state
            .store()
            .create_session(&workspace.id, &profile, &selection, None)?;
    journal.record_user_message("first message")?;
    drop(journal);
    state.handle(Request::RenameSession(crate::protocol::RenameSession {
        id: id.clone(),
        name: Some("remembered".into()),
    }))?;
    drop(state);

    let reopened = start();
    let Response::StoredSession(session) = reopened.handle(Request::StoredSession {
        id: id.clone(),
        raw: true,
    })?
    else {
        panic!("expected stored session")
    };
    assert_eq!(session.summary.name.as_deref(), Some("remembered"));
    assert_eq!(session.events.len(), 1);
    assert!(
        matches!(reopened.handle(Request::InteractionActions{id})?,Response::InteractionActions(actions) if actions.len()==2)
    );
    assert!(!root.exists());
    Ok(())
}
