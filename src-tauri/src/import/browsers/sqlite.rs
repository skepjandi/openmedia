//! Opening another browser's database. The browser may be running and holds the file open, so the
//! database (and its write-ahead log, which holds the newest rows) is copied to a private folder
//! and read from there; the original is never opened, and the copy is deleted afterwards.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use rusqlite::{Connection, OpenFlags};
use uuid::Uuid;

use crate::error::{Error, Result};

/// Larger databases are not copied; a history this large is not worth the wait.
const MAX_DATABASE_BYTES: u64 = 1024 * 1024 * 1024;

const FOLDER_PREFIX: &str = "openmedia-import-";
/// Folders left by a run that was killed mid-import; the next import removes them.
const STALE_AFTER: Duration = Duration::from_secs(60 * 60);

/// A private copy of one database, deleted when dropped.
pub struct Snapshot {
    folder: PathBuf,
    database: PathBuf,
}

impl Snapshot {
    /// Copies `source` (and `source-wal` when there is one). `Ok(None)` when it does not exist.
    pub fn of(source: &Path) -> Result<Option<Self>> {
        let Ok(meta) = fs::metadata(source) else {
            return Ok(None);
        };
        if meta.len() > MAX_DATABASE_BYTES {
            return Err(Error::Import(
                "that browser's data is too large to read".into(),
            ));
        }
        let root = std::env::temp_dir();
        sweep(&root, SystemTime::now());
        let folder = root.join(format!("{FOLDER_PREFIX}{}", Uuid::new_v4()));
        private_folder(&folder)?;
        let snapshot = Self {
            database: folder.join("data.sqlite"),
            folder,
        };
        copy(source, &snapshot.database)?;
        let mut wal = source.as_os_str().to_owned();
        wal.push("-wal");
        let wal = PathBuf::from(wal);
        if wal.is_file() {
            copy(&wal, &snapshot.folder.join("data.sqlite-wal"))?;
        }
        Ok(Some(snapshot))
    }

    pub fn open(&self) -> Result<Connection> {
        Connection::open_with_flags(&self.database, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| Error::Import("could not read that browser's data".into()))
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::copy(from, to).map(drop).map_err(|error| denied(&error))
}

fn sweep(root: &Path, now: SystemTime) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry
            .file_name()
            .to_string_lossy()
            .starts_with(FOLDER_PREFIX)
        {
            continue;
        }
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > STALE_AFTER);
        if stale {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// What the person can do about a file that cannot be read.
pub fn denied(error: &std::io::Error) -> Error {
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        Error::Import(
            "this app is not allowed to read that browser's files. On a Mac, allow it under System Settings > Privacy & Security > Full Disk Access, or use the exported files instead".into(),
        )
    } else {
        Error::Import("could not read that browser's files".into())
    }
}

#[cfg(unix)]
fn private_folder(folder: &Path) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new()
        .mode(0o700)
        .create(folder)
        .map_err(|error| denied(&error))
}

#[cfg(not(unix))]
fn private_folder(folder: &Path) -> Result<()> {
    fs::create_dir(folder).map_err(|error| denied(&error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_old_import_folders_are_swept() {
        let root = std::env::temp_dir().join(format!("openmedia-sweep-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let stale = root.join(format!("{FOLDER_PREFIX}stale"));
        let unrelated = root.join("other-app");
        let file = root.join(format!("{FOLDER_PREFIX}file"));
        fs::create_dir(&stale).unwrap();
        fs::create_dir(&unrelated).unwrap();
        fs::write(&file, b"x").unwrap();
        let now = SystemTime::now();
        sweep(&root, now);
        assert!(stale.is_dir());
        sweep(&root, now + Duration::from_secs(2 * 60 * 60));
        assert!(!stale.exists());
        assert!(unrelated.is_dir());
        assert!(file.is_file());
        fs::remove_dir_all(&root).unwrap();
    }
}
