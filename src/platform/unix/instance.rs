//! One running copy per user: an exclusive lock on a file. The OS releases the lock when the
//! process exits, crashes included, so a stale file never blocks the next start.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::PathBuf;

/// Held for the lifetime of the process.
pub struct InstanceLock {
    _file: Option<File>,
}

/// `None` when another copy already holds the lock. If the lock file cannot be opened at all,
/// the app still starts: a second icon is better than no icon.
pub fn acquire() -> Option<InstanceLock> {
    let Ok(file) = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path())
    else {
        return Some(InstanceLock { _file: None });
    };
    match file.try_lock() {
        Ok(()) => Some(InstanceLock { _file: Some(file) }),
        Err(TryLockError::WouldBlock) => None,
        Err(TryLockError::Error(_)) => Some(InstanceLock { _file: None }),
    }
}

/// `$XDG_RUNTIME_DIR` is private to the user (Linux). Otherwise the temp dir, which is per user
/// on macOS; on a shared `/tmp` the user name keeps users apart.
fn path() -> PathBuf {
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        return PathBuf::from(dir).join("battery-tray.lock");
    }
    let user = std::env::var("USER").unwrap_or_default();
    std::env::temp_dir().join(format!("battery-tray-{user}.lock"))
}
