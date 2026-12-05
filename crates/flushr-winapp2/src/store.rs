//! The downloaded winapp2.ini and its metadata, kept in a folder the caller chooses
//! (the app uses `community\` inside the per-user data folder).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// File name of the stored winapp2.ini.
pub const INI_FILE: &str = "Winapp2.ini";

/// The folder, inside the app data folder, that holds the stored file.
pub const DIR: &str = "community";

/// File name of the metadata stored next to it.
pub const META_FILE: &str = "winapp2.json";

/// Age after which a weekly check is due, in seconds.
pub const CHECK_INTERVAL_SECS: u64 = 7 * 24 * 60 * 60;

/// What is known about the stored file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    /// Value of the `; Version:` header.
    pub version: Option<String>,
    /// When it was downloaded, in seconds since the Unix epoch (0 when unknown).
    pub downloaded: u64,
    /// Where it was downloaded from (empty when unknown).
    pub url: String,
    /// Size in bytes.
    pub bytes: u64,
}

impl Meta {
    /// Whether a weekly check is due at `now` (seconds since the Unix epoch).
    #[must_use]
    pub fn check_due(&self, now: u64) -> bool {
        now.saturating_sub(self.downloaded) > CHECK_INTERVAL_SECS
    }
}

/// The stored file with its metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    /// The file's text.
    pub text: String,
    /// Its metadata.
    pub meta: Meta,
}

/// Errors reading or writing the stored file. Each names the file involved.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The file could not be read or written.
    #[error("{}: {source}", path.display())]
    Io {
        /// File involved.
        path: PathBuf,
        /// Underlying error.
        source: io::Error,
    },
    /// The stored file is not UTF-8 text.
    #[error("{}: not UTF-8 text", path.display())]
    NotText {
        /// File involved.
        path: PathBuf,
    },
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> StoreError + '_ {
    move |source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// The value of the `; Version:` header before the first entry.
#[must_use]
pub fn header_version(text: &str) -> Option<String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| {
            let rest = line.strip_prefix(';')?.trim_start();
            let (key, value) = rest.split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case("version")
                .then(|| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        })
}

/// Reads the stored file from `dir`. `None` when there is none.
///
/// Missing or unreadable metadata next to a present file is rebuilt from the file
/// (version from its header, download time unknown).
///
/// # Errors
///
/// The file exists but cannot be read or is not UTF-8.
pub fn read(dir: &Path) -> Result<Option<Stored>, StoreError> {
    let ini = dir.join(INI_FILE);
    let bytes = match fs::read(&ini) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io_error(&ini)(error)),
    };
    let text = String::from_utf8(bytes).map_err(|_| StoreError::NotText { path: ini })?;
    let meta = fs::read(dir.join(META_FILE))
        .ok()
        .and_then(|json| serde_json::from_slice::<Meta>(&json).ok())
        .unwrap_or_else(|| Meta {
            version: header_version(&text),
            downloaded: 0,
            url: String::new(),
            bytes: text.len() as u64,
        });
    Ok(Some(Stored { text, meta }))
}

/// Stores `text` and `meta` in `dir`, creating it. Each file is written to a temporary
/// file and renamed over the old one.
///
/// # Errors
///
/// A file cannot be written.
pub fn write(dir: &Path, text: &str, meta: &Meta) -> Result<(), StoreError> {
    fs::create_dir_all(dir).map_err(io_error(dir))?;
    write_atomic(&dir.join(INI_FILE), text.as_bytes())?;
    let mut json = serde_json::to_vec_pretty(meta).map_err(|error| StoreError::Io {
        path: dir.join(META_FILE),
        source: io::Error::other(error),
    })?;
    json.push(b'\n');
    write_atomic(&dir.join(META_FILE), &json)
}

/// Deletes the stored file and its metadata. Missing files are fine.
///
/// # Errors
///
/// A file exists but cannot be deleted.
pub fn remove(dir: &Path) -> Result<(), StoreError> {
    for name in [INI_FILE, META_FILE] {
        let path = dir.join(name);
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(io_error(&path)(error));
            }
            _ => {}
        }
    }
    Ok(())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes).map_err(io_error(&tmp))?;
    fs::rename(&tmp, path).map_err(io_error(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(version: &str) -> Meta {
        Meta {
            version: Some(version.to_owned()),
            downloaded: 1_000,
            url: "https://example.test/Winapp2.ini".to_owned(),
            bytes: 10,
        }
    }

    #[test]
    fn nothing_stored_is_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(&dir.path().join("community")).unwrap(), None);
        remove(dir.path()).unwrap();
    }

    #[test]
    fn write_read_and_remove() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("community");
        write(&folder, "; Version: 1\n", &meta("1")).unwrap();
        let stored = read(&folder).unwrap().unwrap();
        assert_eq!(stored.text, "; Version: 1\n");
        assert_eq!(stored.meta, meta("1"));
        let names: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
        remove(&folder).unwrap();
        assert_eq!(read(&folder).unwrap(), None);
    }

    #[test]
    fn broken_metadata_is_rebuilt_from_the_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(INI_FILE), "; Version: 261121\n[A *]\n").unwrap();
        fs::write(dir.path().join(META_FILE), "{ nope").unwrap();
        let stored = read(dir.path()).unwrap().unwrap();
        assert_eq!(stored.meta.version.as_deref(), Some("261121"));
        assert_eq!(stored.meta.downloaded, 0);
    }

    #[test]
    fn binary_files_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(INI_FILE), [0xff, 0xfe]).unwrap();
        assert!(matches!(read(dir.path()), Err(StoreError::NotText { .. })));
    }

    #[test]
    fn header_versions_and_check_due() {
        assert_eq!(
            header_version("; Version: 261121\n").as_deref(),
            Some("261121")
        );
        assert_eq!(header_version("[A *]\n; Version: 1\n"), None);
        assert_eq!(header_version("<html>"), None);
        let meta = meta("1");
        assert!(!meta.check_due(1_000 + CHECK_INTERVAL_SECS));
        assert!(meta.check_due(1_000 + 8 * 24 * 60 * 60));
    }
}
