//! `selections.json`: the last selection of every source.

use std::collections::BTreeMap;
use std::path::Path;

use flushr_core::catalog::SourceSelection;
use flushr_core::rules::CleanerId;

use crate::recovery::{self, Loaded};
use crate::{SettingsError, write_atomic};

/// File name of the remembered selections inside the config folder.
pub const SELECTIONS_FILE: &str = "selections.json";

/// Remembered selection per source, keyed by cleaner id.
pub type Selections = BTreeMap<CleanerId, SourceSelection>;

/// Loads `selections.json` from the config folder.
///
/// # Errors
///
/// [`SettingsError::NoConfigDir`] only; damaged files are recovered.
pub fn load_selections() -> Result<Loaded<Selections>, SettingsError> {
    Ok(load_selections_from(&crate::config_dir()?))
}

/// Loads `selections.json` from `dir`. Missing → empty; damaged → moved aside to
/// `selections.json.<seconds>.bak` and empty; never fails.
#[must_use]
pub fn load_selections_from(dir: &Path) -> Loaded<Selections> {
    let path = dir.join(SELECTIONS_FILE);
    let (value, recovered) = match recovery::read_text(&path) {
        Ok(None) => (Selections::new(), None),
        Ok(Some(text)) => match serde_json::from_str(&text) {
            Ok(value) => (value, None),
            Err(error) => (
                Selections::new(),
                Some(recovery::move_aside(&path, error.to_string())),
            ),
        },
        Err(recovery) => (Selections::new(), Some(recovery)),
    };
    Loaded { value, recovered }
}

/// Saves the selections to the config folder.
///
/// # Errors
///
/// See [`save_selections_to`].
pub fn save_selections(selections: &Selections) -> Result<(), SettingsError> {
    save_selections_to(&crate::config_dir()?, selections)
}

/// Saves `selections` as `selections.json` in `dir`, atomically.
///
/// # Errors
///
/// The folder or file cannot be written.
pub fn save_selections_to(dir: &Path, selections: &Selections) -> Result<(), SettingsError> {
    let path = dir.join(SELECTIONS_FILE);
    let mut json =
        serde_json::to_string_pretty(selections).map_err(|error| SettingsError::Parse {
            path: path.clone(),
            message: error.to_string(),
        })?;
    json.push('\n');
    write_atomic(&path, json.as_bytes())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use flushr_core::rules::OptionId;

    use super::*;

    fn dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"))
    }

    #[test]
    fn selections_round_trip() {
        let dir = dir();
        let mut selection = SourceSelection::default();
        selection.selected.insert(OptionId::new("cookies"));
        let selections = Selections::from([(CleanerId::new("google_chrome"), selection)]);
        assert!(save_selections_to(dir.path(), &selections).is_ok());
        let loaded = load_selections_from(dir.path());
        assert_eq!(loaded.recovered, None);
        assert_eq!(loaded.value, selections);
    }

    #[test]
    fn missing_file_is_empty() {
        let dir = dir();
        assert_eq!(load_selections_from(dir.path()).value, Selections::new());
    }

    #[test]
    fn damaged_file_is_moved_aside() {
        let dir = dir();
        let _ = fs::write(dir.path().join(SELECTIONS_FILE), "[1, 2]");
        let loaded = load_selections_from(dir.path());
        assert_eq!(loaded.value, Selections::new());
        let recovery = loaded.recovered.unwrap_or_else(|| panic!("no recovery"));
        assert_ne!(recovery.reason, "");
        let backup = recovery.backup.unwrap_or_default();
        assert_eq!(fs::read_to_string(backup).ok().as_deref(), Some("[1, 2]"));
    }
}
