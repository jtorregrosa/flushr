//! Loading files that must never stop the app: damaged files are moved aside.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A value loaded from the config folder, with what happened if the file was damaged.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded<T> {
    /// The loaded value, or the defaults after a recovery.
    pub value: T,
    /// Set when the file could not be used.
    pub recovered: Option<Recovery>,
}

/// Why a file was not used and where it was kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovery {
    /// File that could not be used.
    pub file: PathBuf,
    /// Backup of the damaged file, when it could be moved aside.
    pub backup: Option<PathBuf>,
    /// What was wrong.
    pub reason: String,
}

impl std::fmt::Display for Recovery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = self.file.file_name().map_or_else(
            || self.file.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        match &self.backup {
            Some(backup) => write!(
                f,
                "{name} was damaged ({}); kept a backup at {} and used the defaults",
                self.reason,
                backup.display()
            ),
            None => write!(
                f,
                "{name} could not be used ({}); used the defaults",
                self.reason
            ),
        }
    }
}

/// Reads `path` as text. `Ok(None)` when it does not exist; `Err` holds a recovery
/// without backup when it exists but cannot be read.
pub(crate) fn read_text(path: &Path) -> Result<Option<String>, Recovery> {
    match fs::read(path) {
        Ok(bytes) => {
            let bytes = bytes
                .strip_prefix(b"\xEF\xBB\xBF")
                .unwrap_or(&bytes)
                .to_vec();
            String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| move_aside(path, "not UTF-8 text".into()))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Recovery {
            file: path.to_path_buf(),
            backup: None,
            reason: error.to_string(),
        }),
    }
}

/// Moves a damaged file to `<name>.<seconds>.bak` (with `-N` when taken).
pub(crate) fn move_aside(path: &Path, reason: String) -> Recovery {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let mut backup = None;
    for attempt in 0..100_u32 {
        let mut name = path.as_os_str().to_owned();
        if attempt == 0 {
            name.push(format!(".{seconds}.bak"));
        } else {
            name.push(format!(".{seconds}-{attempt}.bak"));
        }
        let candidate = PathBuf::from(name);
        if candidate.exists() {
            continue;
        }
        if fs::rename(path, &candidate).is_ok() {
            backup = Some(candidate);
        }
        break;
    }
    Recovery {
        file: path.to_path_buf(),
        backup,
        reason,
    }
}
