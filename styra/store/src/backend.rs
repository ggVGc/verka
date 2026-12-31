use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Storage primitives used by Store. Implementations need no OS file handles.
/// Directory listings include only immediate, non-symlink subdirectories.
pub trait Backend: Send + Sync {
    fn open(&self, path: &Path) -> io::Result<Box<dyn Read>>;
    /// Create and truncate a journal, or append to an existing one.
    fn journal(&self, path: &Path, create: bool) -> io::Result<Box<dyn Write + Send>>;
    fn write(&self, path: &Path, data: &[u8]) -> io::Result<()>;
    /// Sync the bytes before returning. Append creates the file if missing.
    fn write_synced(&self, path: &Path, data: &[u8], append: bool) -> io::Result<()>;
    /// Repair an unterminated tail, append one complete line and sync it.
    fn append_record(&self, path: &Path, line: &[u8]) -> io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove_file(&self, path: &Path) -> io::Result<()>;
    fn create_dir_all(&self, path: &Path) -> io::Result<()>;
    fn remove_dir(&self, path: &Path) -> io::Result<()>;
    fn directories(&self, path: &Path) -> io::Result<Vec<PathBuf>>;
    fn is_dir(&self, path: &Path) -> bool;
    fn exists(&self, path: &Path) -> bool;
    fn modified(&self, path: &Path) -> io::Result<SystemTime>;
}

impl dyn Backend {
    pub(crate) fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.open(path)?.read_to_end(&mut bytes)?;
        Ok(bytes)
    }
    pub(crate) fn read_to_string(&self, path: &Path) -> io::Result<String> {
        io::read_to_string(self.open(path)?)
    }
}

pub(super) struct Filesystem {
    // All clones and open journals share ownership of the standalone store.
    pub(super) _lock: Option<File>,
}

impl Backend for Filesystem {
    fn open(&self, path: &Path) -> io::Result<Box<dyn Read>> {
        Ok(Box::new(File::open(path)?))
    }

    fn journal(&self, path: &Path, create: bool) -> io::Result<Box<dyn Write + Send>> {
        Ok(Box::new(
            OpenOptions::new()
                .write(true)
                .create(create)
                .truncate(create)
                .append(!create)
                .open(path)?,
        ))
    }

    fn write(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        fs::write(path, data)
    }

    fn write_synced(&self, path: &Path, data: &[u8], append: bool) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .append(append)
            .truncate(!append)
            .open(path)?;
        file.write_all(data)?;
        file.sync_all()
    }

    fn append_record(&self, path: &Path, line: &[u8]) -> io::Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(path)?;
        discard_incomplete_tail(&mut file)?;
        file.write_all(line)?;
        file.sync_data()
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        fs::remove_file(path)
    }

    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        fs::create_dir_all(path)
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        fs::remove_dir(path)
    }

    fn directories(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
        fs::read_dir(path)?
            .filter_map(|entry| match entry {
                Ok(e) if e.file_type().is_ok_and(|t| t.is_dir()) => Some(Ok(e.path())),
                Ok(_) => None,
                Err(e) => Some(Err(e)),
            })
            .collect()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn modified(&self, path: &Path) -> io::Result<SystemTime> {
        fs::metadata(path)?.modified()
    }
}

/// Recover only an unterminated tail, never hide corruption in a complete
/// record. Scan backwards in blocks, so ordinary appends only read one byte.
fn discard_incomplete_tail(file: &mut File) -> io::Result<()> {
    let mut end = file.metadata()?.len();
    if end == 0 {
        return Ok(());
    }
    file.seek(SeekFrom::Start(end - 1))?;
    let mut last = [0];
    file.read_exact(&mut last)?;
    if last[0] == b'\n' {
        return Ok(());
    }
    let mut buffer = [0; 4096];
    while end > 0 {
        let start = end.saturating_sub(buffer.len() as u64);
        let block = &mut buffer[..(end - start) as usize];
        file.seek(SeekFrom::Start(start))?;
        file.read_exact(block)?;
        if let Some(index) = block.iter().rposition(|byte| *byte == b'\n') {
            file.set_len(start + index as u64 + 1)?;
            return Ok(());
        }
        end = start;
    }
    file.set_len(0)?;
    Ok(())
}
