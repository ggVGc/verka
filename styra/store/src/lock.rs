use anyhow::{bail, Context, Result};
use std::fs::{File, OpenOptions};
use std::os::unix::{fs::OpenOptionsExt, io::AsRawFd};
use std::path::Path;
const STANDALONE_LOCK_FILE: &str = "standalone.lock";

/// Take exclusive ownership of the standalone store for this process. The
/// returned file keeps the advisory lock until the in-process server drops.
pub(super) fn lock_standalone_store(store: &Path) -> Result<File> {
    let path = store.join(STANDALONE_LOCK_FILE);
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(&path)
        .with_context(|| format!("opening standalone lock {}", path.display()))?;
    let result = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if result == -1 {
        let error = std::io::Error::last_os_error();
        if error
            .raw_os_error()
            .is_some_and(|code| code == libc::EWOULDBLOCK || code == libc::EAGAIN)
        {
            bail!(
                "another Styra standalone process is already using {}",
                store.display()
            );
        }
        return Err(error).with_context(|| format!("locking standalone store {}", store.display()));
    }
    Ok(file)
}

#[cfg(test)]
mod tests;
