//! User settings.
//!
//! Everything lives in the per-user config folder ([`config_dir`]), which the
//! `FLUSHR_CONFIG_DIR` environment variable overrides (used by tests). Writes are atomic: a
//! temporary file next to the target is renamed over it.
//!
//! The folder holds three files:
//!
//! - `settings.toml` ([`Settings`]): versioned preferences. Missing keys take safe
//!   defaults, unknown keys are ignored, and a damaged or newer file is moved aside to
//!   `settings.toml.<seconds>.bak` and the defaults are used; loading never fails.
//!   [`update_settings`] changes one key and saves at once.
//! - `selections.json` ([`Selections`]): the last selection of every source, recovered
//!   the same way.
//! - `cookies-to-keep.json`: the *cookies to keep* list. A missing list is empty; a list
//!   that cannot be read is an error, never an empty list, so cookie cleaning fails safe.
//!
//! ```
//! use flushr_core::cookies::KeepList;
//! let dir = std::env::temp_dir().join(format!("flushr-doc-{}", std::process::id()));
//! let list = KeepList::from_domains(["github.com"]).unwrap();
//! flushr_settings::save_keep_list_to(&dir, &list).unwrap();
//! assert_eq!(flushr_settings::load_keep_list_from(&dir).unwrap(), list);
//!
//! flushr_settings::update_settings_in(&dir, "general.theme", "ink").unwrap();
//! let loaded = flushr_settings::load_settings_from(&dir);
//! assert_eq!(loaded.value.general.theme, flushr_settings::Theme::Ink);
//! # std::fs::remove_dir_all(&dir).unwrap();
//! ```
#![forbid(unsafe_code)]

mod recovery;
mod selections;
mod settings;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use flushr_core::cookies::KeepList;

pub use recovery::{Loaded, Recovery};
pub use selections::{
    SELECTIONS_FILE, Selections, load_selections, load_selections_from, save_selections,
    save_selections_to,
};
pub use settings::{
    Advanced, Cleaning, Confirm, General, Language, SETTINGS_FILE, SETTINGS_VERSION, SetError,
    Settings, Theme, UpdateError, Updates, load_settings, load_settings_from, normalize_location,
    save_settings, save_settings_to, update_settings, update_settings_in,
};

/// Environment variable that overrides the config folder.
pub const CONFIG_DIR_ENV: &str = "FLUSHR_CONFIG_DIR";

/// File name of the cookies to keep list inside the config folder.
pub const KEEP_LIST_FILE: &str = "cookies-to-keep.json";

/// Errors reading or writing settings. Each names the file involved.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// The per-user config folder could not be determined.
    #[error("cannot determine the config folder; set {CONFIG_DIR_ENV}")]
    NoConfigDir,
    /// The file could not be read or written.
    #[error("{}: {source}", path.display())]
    Io {
        /// File involved.
        path: PathBuf,
        /// Underlying error.
        source: io::Error,
    },
    /// The file content is not valid.
    #[error("{}: {message}", path.display())]
    Parse {
        /// File involved.
        path: PathBuf,
        /// What is wrong.
        message: String,
    },
}

/// The flushr config folder: `FLUSHR_CONFIG_DIR` when set, else the per-user one.
///
/// # Errors
///
/// [`SettingsError::NoConfigDir`] when no home folder can be found.
pub fn config_dir() -> Result<PathBuf, SettingsError> {
    if let Some(dir) = std::env::var_os(CONFIG_DIR_ENV).filter(|dir| !dir.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    directories::ProjectDirs::from("io.github", "jtorregrosa", "flushr")
        .map(|dirs| dirs.config_dir().to_path_buf())
        .ok_or(SettingsError::NoConfigDir)
}

/// Environment variable that overrides the data folder.
pub const DATA_DIR_ENV: &str = "FLUSHR_DATA_DIR";

/// The flushr data folder for downloaded files (machine-local, not roaming):
/// `FLUSHR_DATA_DIR` when set, else the per-user local data folder.
///
/// # Errors
///
/// [`SettingsError::NoConfigDir`] when no home folder can be found.
pub fn data_dir() -> Result<PathBuf, SettingsError> {
    if let Some(dir) = std::env::var_os(DATA_DIR_ENV).filter(|dir| !dir.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    directories::ProjectDirs::from("io.github", "jtorregrosa", "flushr")
        .map(|dirs| dirs.data_local_dir().to_path_buf())
        .ok_or(SettingsError::NoConfigDir)
}

/// Loads the keep list from the config folder.
///
/// # Errors
///
/// See [`load_keep_list_from`].
pub fn load_keep_list() -> Result<KeepList, SettingsError> {
    load_keep_list_from(&config_dir()?)
}

/// Saves the keep list to the config folder.
///
/// # Errors
///
/// See [`save_keep_list_to`].
pub fn save_keep_list(list: &KeepList) -> Result<(), SettingsError> {
    save_keep_list_to(&config_dir()?, list)
}

/// Loads `cookies-to-keep.json` from `dir`. A missing file is an empty list.
///
/// # Errors
///
/// The file cannot be read, is not a JSON array of strings, or holds an invalid domain.
pub fn load_keep_list_from(dir: &Path) -> Result<KeepList, SettingsError> {
    let path = dir.join(KEEP_LIST_FILE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(KeepList::new()),
        Err(source) => return Err(SettingsError::Io { path, source }),
    };
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    serde_json::from_slice(text).map_err(|error| SettingsError::Parse {
        path,
        message: error.to_string(),
    })
}

/// Saves `list` as `cookies-to-keep.json` in `dir`, creating the folder.
///
/// # Errors
///
/// The folder or file cannot be written.
pub fn save_keep_list_to(dir: &Path, list: &KeepList) -> Result<(), SettingsError> {
    let mut json = serde_json::to_string_pretty(list).map_err(|error| SettingsError::Parse {
        path: dir.join(KEEP_LIST_FILE),
        message: error.to_string(),
    })?;
    json.push('\n');
    write_atomic(&dir.join(KEEP_LIST_FILE), json.as_bytes())
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), SettingsError> {
    let io_error = |source| SettingsError::Io {
        path: path.to_path_buf(),
        source,
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io_error)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes).map_err(io_error)?;
    fs::rename(&tmp, path).map_err(|source| {
        let _ = fs::remove_file(&tmp);
        io_error(source)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn missing_file_is_an_empty_list() {
        let dir = dir();
        assert!(matches!(load_keep_list_from(dir.path()), Ok(list) if list.is_empty()));
    }

    #[test]
    fn round_trip_and_no_temporary_file_left() {
        let dir = dir();
        let nested = dir.path().join("a").join("b");
        let list = KeepList::from_domains(["google.com", "github.com"]).unwrap_or_default();
        assert!(save_keep_list_to(&nested, &list).is_ok());
        assert_eq!(load_keep_list_from(&nested).ok(), Some(list));
        let names: Vec<_> = fs::read_dir(&nested)
            .map(|entries| entries.flatten().map(|e| e.file_name()).collect())
            .unwrap_or_default();
        assert_eq!(names, vec![std::ffi::OsString::from(KEEP_LIST_FILE)]);
    }

    #[test]
    fn byte_order_mark_is_accepted() {
        let dir = dir();
        let _ = fs::write(
            dir.path().join(KEEP_LIST_FILE),
            b"\xEF\xBB\xBF[\" .GitHub.com\"]",
        );
        let list = load_keep_list_from(dir.path()).ok();
        assert_eq!(
            list.map(|l| l.iter().map(str::to_owned).collect::<Vec<_>>()),
            Some(vec!["github.com".to_owned()])
        );
    }

    #[test]
    fn invalid_content_is_an_error_naming_the_file() {
        for content in [r#"{"keep": "google.com"}"#, r#"["a b"]"#, "[1]", "not json"] {
            let dir = dir();
            let _ = fs::write(dir.path().join(KEEP_LIST_FILE), content);
            match load_keep_list_from(dir.path()) {
                Err(error @ SettingsError::Parse { .. }) => {
                    assert!(error.to_string().contains(KEEP_LIST_FILE), "{error}");
                }
                other => panic!("{content}: {other:?}"),
            }
        }
    }
}
