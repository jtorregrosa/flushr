//! `settings.toml`: the user's preferences.

use std::path::Path;

use flushr_core::size::Units;
use serde::{Deserialize, Serialize};

use crate::recovery::{self, Loaded, Recovery};
use crate::{SettingsError, write_atomic};

/// File name of the settings inside the config folder.
pub const SETTINGS_FILE: &str = "settings.toml";

/// Version written to `settings.toml`. Files with a newer version are not read.
pub const SETTINGS_VERSION: i64 = 1;

/// Sections in display order.
const SECTIONS: [&str; 4] = ["general", "cleaning", "updates", "advanced"];

/// Every setting. Missing keys take their default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Appearance and formatting.
    pub general: General,
    /// What gets cleaned and how.
    pub cleaning: Cleaning,
    /// Update checks and community rules.
    pub updates: Updates,
    /// Diagnostics.
    pub advanced: Advanced,
}

/// Appearance and formatting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// Colour theme.
    pub theme: Theme,
    /// Size units.
    pub units: Units,
    /// Interface language.
    pub language: Language,
    /// Reopen the window where it was.
    pub remember_window: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            units: Units::Iec,
            language: Language::Auto,
            remember_window: true,
        }
    }
}

/// Colour theme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Follow Windows.
    #[default]
    System,
    /// Light.
    Paper,
    /// Dark.
    Ink,
}

/// Interface language.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// Follow Windows (English until more languages ship).
    #[default]
    Auto,
    /// English.
    En,
}

/// What gets cleaned and how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cleaning {
    /// Hide sources whose application was not found.
    pub only_installed: bool,
    /// Close the window after a flush.
    pub close_after_flush: bool,
    /// How risky flushes are confirmed.
    pub confirm: Confirm,
    /// Extra folders to clean, absolute paths.
    pub custom_locations: Vec<String>,
    /// Folders searched for developer projects, absolute paths. Empty means every fixed
    /// drive, skipping system and app data folders.
    pub project_roots: Vec<String>,
    /// Projects unchanged for more than this many days are selected by default.
    pub project_idle_days: u32,
}

impl Default for Cleaning {
    fn default() -> Self {
        Self {
            only_installed: true,
            close_after_flush: false,
            confirm: Confirm::Hold,
            custom_locations: Vec::new(),
            project_roots: Vec::new(),
            project_idle_days: 30,
        }
    }
}

/// How risky flushes are confirmed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confirm {
    /// Hold the Flush button.
    #[default]
    Hold,
    /// Type to confirm.
    Type,
}

/// Update checks and community rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    /// Check for new versions.
    pub check: bool,
    /// Include beta versions.
    pub beta: bool,
    /// Use the community cleaners from winapp2.ini.
    pub community_cleaners: bool,
}

impl Default for Updates {
    fn default() -> Self {
        Self {
            check: true,
            beta: false,
            community_cleaners: false,
        }
    }
}

/// Diagnostics.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Advanced {
    /// Write a debug log.
    pub debug_log: bool,
}

/// Why a setting could not be changed. Nothing is saved.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SetError {
    /// The key does not exist.
    #[error("unknown setting `{key}`; known settings: {}", known.join(", "))]
    UnknownKey {
        /// Key given.
        key: String,
        /// Every dotted key.
        known: Vec<String>,
    },
    /// The value does not fit the setting.
    #[error("invalid value for `{key}`: {message}")]
    InvalidValue {
        /// Key given.
        key: String,
        /// What is wrong, naming the allowed values where possible.
        message: String,
    },
}

/// Why a single-key update failed.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// The change was rejected.
    #[error(transparent)]
    Set(#[from] SetError),
    /// The settings could not be saved.
    #[error(transparent)]
    Save(#[from] SettingsError),
}

impl Settings {
    /// Every setting as `(dotted key, value)`, sections in display order.
    #[must_use]
    pub fn keys(&self) -> Vec<(String, toml::Value)> {
        let Ok(table) = toml::Table::try_from(self) else {
            return Vec::new();
        };
        let mut keys = Vec::new();
        for section in SECTIONS {
            if let Some(toml::Value::Table(fields)) = table.get(section) {
                for (name, value) in fields {
                    keys.push((format!("{section}.{name}"), value.clone()));
                }
            }
        }
        keys
    }

    /// Changes one setting. `value` is read as TOML (`true`, `"ink"`, `['C:\Logs']`);
    /// text that is not TOML is taken as a string, and a string given for a list
    /// becomes a one-item list.
    ///
    /// # Errors
    ///
    /// [`SetError`] when the key is unknown or the value does not fit; `self` is unchanged.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), SetError> {
        let unknown = || SetError::UnknownKey {
            key: key.to_owned(),
            known: self.keys().into_iter().map(|(key, _)| key).collect(),
        };
        let mut table = toml::Table::try_from(&*self).map_err(|error| invalid(key, &error))?;
        let (section, name) = key.split_once('.').ok_or_else(unknown)?;
        let Some(toml::Value::Table(fields)) = table.get_mut(section) else {
            return Err(unknown());
        };
        let Some(current) = fields.get(name) else {
            return Err(unknown());
        };
        let mut parsed = parse_value(value);
        if let (toml::Value::Array(_), toml::Value::String(_)) = (current, &parsed) {
            parsed = toml::Value::Array(vec![parsed]);
        }
        fields.insert(name.to_owned(), parsed);
        let mut updated: Self = table
            .try_into()
            .map_err(|error: toml::de::Error| invalid(key, &error.message()))?;
        updated.normalize()?;
        *self = updated;
        Ok(())
    }

    /// Normalizes and checks values the type system cannot.
    fn normalize(&mut self) -> Result<(), SetError> {
        self.cleaning.custom_locations =
            normalize_locations("cleaning.custom_locations", &self.cleaning.custom_locations)?;
        self.cleaning.project_roots =
            normalize_locations("cleaning.project_roots", &self.cleaning.project_roots)?;
        if !(1..=3650).contains(&self.cleaning.project_idle_days) {
            return Err(SetError::InvalidValue {
                key: "cleaning.project_idle_days".into(),
                message: "must be between 1 and 3650 days".into(),
            });
        }
        Ok(())
    }
}

/// Normalizes a list of absolute folders, dropping repeats (case ignored).
fn normalize_locations(key: &str, raw: &[String]) -> Result<Vec<String>, SetError> {
    let mut seen = std::collections::BTreeSet::new();
    let mut locations = Vec::new();
    for raw in raw {
        let path = normalize_location(raw).ok_or_else(|| SetError::InvalidValue {
            key: key.into(),
            message: format!("`{raw}` is not an absolute path"),
        })?;
        if seen.insert(path.to_lowercase()) {
            locations.push(path);
        }
    }
    Ok(locations)
}

fn invalid(key: &str, error: &impl std::fmt::Display) -> SetError {
    SetError::InvalidValue {
        key: key.to_owned(),
        message: error.to_string(),
    }
}

/// Reads `value` as a TOML value, else as a plain string.
fn parse_value(value: &str) -> toml::Value {
    toml::from_str::<toml::Table>(&format!("v = {value}"))
        .ok()
        .filter(|table| table.len() == 1)
        .and_then(|mut table| table.remove("v"))
        .unwrap_or_else(|| toml::Value::String(value.to_owned()))
}

/// Normalizes a custom location: backslashes, no repeated or trailing separators
/// (a drive root keeps its `\`). `None` when the path is not absolute.
#[must_use]
pub fn normalize_location(raw: &str) -> Option<String> {
    let text = raw.trim().replace('/', "\\");
    let (prefix, rest) = if let Some(rest) = text.strip_prefix("\\\\") {
        ("\\\\", rest)
    } else {
        ("", text.as_str())
    };
    let parts: Vec<&str> = rest.split('\\').filter(|part| !part.is_empty()).collect();
    if prefix.is_empty() {
        let drive = parts.first()?;
        let bytes = drive.as_bytes();
        let is_drive = bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
        if !is_drive || !rest.starts_with(drive) || rest.get(2..3) != Some("\\") {
            return None;
        }
        let drive = drive.to_ascii_uppercase();
        if parts.len() == 1 {
            return Some(format!("{drive}\\"));
        }
        Some(format!("{drive}\\{}", parts[1..].join("\\")))
    } else {
        // `\\server\share` at least.
        (parts.len() >= 2).then(|| format!("\\\\{}", parts.join("\\")))
    }
}

/// Loads `settings.toml` from the config folder.
///
/// # Errors
///
/// [`SettingsError::NoConfigDir`] only; damaged files are recovered, see [`load_settings_from`].
pub fn load_settings() -> Result<Loaded<Settings>, SettingsError> {
    Ok(load_settings_from(&crate::config_dir()?))
}

/// Loads `settings.toml` from `dir`. A missing file gives the defaults. A file that
/// cannot be parsed, has a newer version or holds invalid values is moved aside to
/// `settings.toml.<seconds>.bak` and the defaults are used; never fails.
#[must_use]
pub fn load_settings_from(dir: &Path) -> Loaded<Settings> {
    let path = dir.join(SETTINGS_FILE);
    let text = match recovery::read_text(&path) {
        Ok(Some(text)) => text,
        Ok(None) => return fresh(Settings::default()),
        Err(recovery) => return recovered(recovery),
    };
    match parse(&text) {
        Ok(settings) => fresh(settings),
        Err(reason) => recovered(recovery::move_aside(&path, reason)),
    }
}

fn fresh<T>(value: T) -> Loaded<T> {
    Loaded {
        value,
        recovered: None,
    }
}

fn recovered<T: Default>(recovery: Recovery) -> Loaded<T> {
    Loaded {
        value: T::default(),
        recovered: Some(recovery),
    }
}

fn parse(text: &str) -> Result<Settings, String> {
    let mut table: toml::Table =
        toml::from_str(text).map_err(|error| error.message().to_owned())?;
    match table.remove("version") {
        None | Some(toml::Value::Integer(SETTINGS_VERSION)) => {}
        Some(toml::Value::Integer(version)) if version > SETTINGS_VERSION => {
            return Err(format!(
                "version {version} is newer than this app supports ({SETTINGS_VERSION})"
            ));
        }
        Some(other) => return Err(format!("unsupported version {other}")),
    }
    let mut settings: Settings = table
        .try_into()
        .map_err(|error: toml::de::Error| error.message().to_owned())?;
    settings.normalize().map_err(|error| error.to_string())?;
    Ok(settings)
}

/// Saves `settings` to the config folder.
///
/// # Errors
///
/// See [`save_settings_to`].
pub fn save_settings(settings: &Settings) -> Result<(), SettingsError> {
    save_settings_to(&crate::config_dir()?, settings)
}

/// Saves `settings` as `settings.toml` in `dir` with the current version, atomically.
///
/// # Errors
///
/// The folder or file cannot be written.
pub fn save_settings_to(dir: &Path, settings: &Settings) -> Result<(), SettingsError> {
    #[derive(Serialize)]
    struct File<'a> {
        version: i64,
        #[serde(flatten)]
        settings: &'a Settings,
    }
    let path = dir.join(SETTINGS_FILE);
    let text = toml::to_string(&File {
        version: SETTINGS_VERSION,
        settings,
    })
    .map_err(|error| SettingsError::Parse {
        path: path.clone(),
        message: error.to_string(),
    })?;
    write_atomic(&path, text.as_bytes())
}

/// Changes one setting in the config folder and saves it at once.
///
/// # Errors
///
/// See [`update_settings_in`].
pub fn update_settings(key: &str, value: &str) -> Result<Loaded<Settings>, UpdateError> {
    update_settings_in(&crate::config_dir()?, key, value)
}

/// Loads the settings in `dir` (recovering if needed), changes `key` and saves. The
/// result carries the new settings and any recovery that happened while loading.
///
/// # Errors
///
/// [`UpdateError::Set`] when the change is rejected (nothing is written), or
/// [`UpdateError::Save`] when the file cannot be written.
pub fn update_settings_in(
    dir: &Path,
    key: &str,
    value: &str,
) -> Result<Loaded<Settings>, UpdateError> {
    let mut loaded = load_settings_from(dir);
    loaded.value.set(key, value)?;
    save_settings_to(dir, &loaded.value)?;
    Ok(loaded)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"))
    }

    fn shown(settings: &Settings) -> Vec<String> {
        settings
            .keys()
            .into_iter()
            .map(|(key, value)| format!("{key} = {value}"))
            .collect()
    }

    fn backups(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .filter(|name| {
                        Path::new(name)
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("bak"))
                    })
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    #[test]
    fn defaults_are_safe() {
        assert_eq!(
            shown(&Settings::default()),
            [
                "general.language = \"auto\"",
                "general.remember_window = true",
                "general.theme = \"system\"",
                "general.units = \"iec\"",
                "cleaning.close_after_flush = false",
                "cleaning.confirm = \"hold\"",
                "cleaning.custom_locations = []",
                "cleaning.only_installed = true",
                "cleaning.project_idle_days = 30",
                "cleaning.project_roots = []",
                "updates.beta = false",
                "updates.check = true",
                "updates.community_cleaners = false",
                "advanced.debug_log = false",
            ]
        );
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = dir();
        assert_eq!(load_settings_from(dir.path()), fresh(Settings::default()));
    }

    #[test]
    fn partial_files_and_unknown_keys() {
        let dir = dir();
        let _ = fs::write(
            dir.path().join(SETTINGS_FILE),
            "[general]\ntheme = \"ink\"\nsparkles = true\n[future]\nx = 1\n",
        );
        let loaded = load_settings_from(dir.path());
        assert_eq!(loaded.recovered, None);
        assert_eq!(loaded.value.general.theme, Theme::Ink);
        assert_eq!(loaded.value.cleaning, Cleaning::default());
    }

    #[test]
    fn files_with_removed_first_run_keys_still_load() {
        let dir = dir();
        let _ = fs::write(
            dir.path().join(SETTINGS_FILE),
            "[general]\ntheme = \"ink\"\nfirst_run_done = true\nmain_browser = \"firefox\"\n",
        );
        let loaded = load_settings_from(dir.path());
        assert_eq!(loaded.recovered, None);
        assert_eq!(loaded.value.general.theme, Theme::Ink);
    }

    #[test]
    fn files_with_the_removed_expert_key_still_load() {
        let dir = dir();
        let _ = fs::write(
            dir.path().join(SETTINGS_FILE),
            "[cleaning]\nexpert = true\nconfirm = \"type\"\n",
        );
        let loaded = load_settings_from(dir.path());
        assert_eq!(loaded.recovered, None);
        assert_eq!(loaded.value.cleaning.confirm, Confirm::Type);
    }

    #[test]
    fn round_trip_writes_the_version_and_no_temporary_file() {
        let dir = dir();
        let mut settings = Settings::default();
        settings.general.units = Units::Si;
        settings.cleaning.custom_locations = vec![r"C:\Logs".into()];
        assert!(save_settings_to(dir.path(), &settings).is_ok());
        let text = fs::read_to_string(dir.path().join(SETTINGS_FILE)).unwrap_or_default();
        assert!(text.starts_with("version = 1\n"), "{text}");
        assert_eq!(load_settings_from(dir.path()), fresh(settings));
        let names: Vec<_> = fs::read_dir(dir.path())
            .map(|entries| entries.flatten().map(|e| e.file_name()).collect())
            .unwrap_or_default();
        assert_eq!(names, vec![std::ffi::OsString::from(SETTINGS_FILE)]);
    }

    #[test]
    fn damaged_files_are_moved_aside() {
        for content in [
            "not = [toml",
            "version = 2\n",
            "version = \"one\"\n",
            "[general]\ntheme = \"neon\"\n",
            "[cleaning]\ncustom_locations = ['logs']\n",
        ] {
            let dir = dir();
            let _ = fs::write(dir.path().join(SETTINGS_FILE), content);
            let loaded = load_settings_from(dir.path());
            assert_eq!(loaded.value, Settings::default(), "{content}");
            let recovery = loaded.recovered.unwrap_or_else(|| panic!("{content}"));
            let backup = recovery.backup.clone().unwrap_or_default();
            assert_eq!(fs::read_to_string(&backup).ok().as_deref(), Some(content));
            assert!(!dir.path().join(SETTINGS_FILE).exists());
            assert_eq!(backups(dir.path()).len(), 1);
            let message = recovery.to_string();
            assert!(
                message.starts_with("settings.toml was damaged ("),
                "{message}"
            );
        }
    }

    #[test]
    fn newer_version_names_the_reason() {
        let dir = dir();
        let _ = fs::write(dir.path().join(SETTINGS_FILE), "version = 2\n");
        let loaded = load_settings_from(dir.path());
        let reason = loaded.recovered.map(|r| r.reason).unwrap_or_default();
        assert!(reason.contains("version 2 is newer"), "{reason}");
    }

    #[test]
    fn set_changes_one_key() {
        let mut settings = Settings::default();
        assert_eq!(settings.set("cleaning.close_after_flush", "true"), Ok(()));
        assert!(settings.cleaning.close_after_flush);
        assert!(matches!(
            settings.set("cleaning.expert", "true"),
            Err(SetError::UnknownKey { .. })
        ));
        assert_eq!(settings.set("general.theme", "ink"), Ok(()));
        assert_eq!(settings.general.theme, Theme::Ink);
        assert_eq!(settings.set("general.units", "\"si\""), Ok(()));
        assert_eq!(settings.general.units, Units::Si);
    }

    #[test]
    fn set_rejects_unknown_keys_and_bad_values() {
        let mut settings = Settings::default();
        let before = settings.clone();
        match settings.set("general.colour", "red") {
            Err(SetError::UnknownKey { known, .. }) => {
                assert!(known.contains(&"general.theme".to_owned()));
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            settings.set("nope", "1"),
            Err(SetError::UnknownKey { .. })
        ));
        match settings.set("general.units", "bits") {
            Err(error @ SetError::InvalidValue { .. }) => {
                let message = error.to_string();
                assert!(
                    message.contains("iec") && message.contains("si"),
                    "{message}"
                );
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            settings.set("cleaning.close_after_flush", "maybe"),
            Err(SetError::InvalidValue { .. })
        ));
        assert_eq!(settings, before);
    }

    #[test]
    fn custom_locations_are_absolute_and_deduplicated() {
        let mut settings = Settings::default();
        assert!(matches!(
            settings.set("cleaning.custom_locations", r"logs\old"),
            Err(SetError::InvalidValue { .. })
        ));
        assert_eq!(
            settings.set("cleaning.custom_locations", r"['C:\Logs', 'c:/logs/']"),
            Ok(())
        );
        assert_eq!(settings.cleaning.custom_locations, [r"C:\Logs"]);
        assert_eq!(
            settings.set("cleaning.custom_locations", r"D:\Tmp\"),
            Ok(())
        );
        assert_eq!(settings.cleaning.custom_locations, [r"D:\Tmp"]);
    }

    #[test]
    fn project_roots_are_absolute_and_deduplicated() {
        let mut settings = Settings::default();
        assert!(matches!(
            settings.set("cleaning.project_roots", "src"),
            Err(SetError::InvalidValue { .. })
        ));
        assert_eq!(
            settings.set(
                "cleaning.project_roots",
                r"['D:\Code', 'd:/code', 'C:\Repos']"
            ),
            Ok(())
        );
        assert_eq!(settings.cleaning.project_roots, [r"D:\Code", r"C:\Repos"]);
    }

    #[test]
    fn project_idle_days_stay_in_range() {
        let mut settings = Settings::default();
        assert_eq!(settings.set("cleaning.project_idle_days", "90"), Ok(()));
        assert_eq!(settings.cleaning.project_idle_days, 90);
        assert!(matches!(
            settings.set("cleaning.project_idle_days", "0"),
            Err(SetError::InvalidValue { .. })
        ));
        assert_eq!(settings.cleaning.project_idle_days, 90);
    }

    #[test]
    fn locations_normalize() {
        let cases = [
            (r"c:\", Some(r"C:\")),
            ("C:/a//b/", Some(r"C:\a\b")),
            (r"\\server\share\x\", Some(r"\\server\share\x")),
            (r"\\server", None),
            ("C:", None),
            ("C:relative", None),
            (r"\rooted", None),
            ("", None),
        ];
        for (raw, expected) in cases {
            assert_eq!(normalize_location(raw).as_deref(), expected, "{raw}");
        }
    }

    #[test]
    fn update_saves_at_once_and_rejections_write_nothing() {
        let dir = dir();
        let loaded = update_settings_in(dir.path(), "cleaning.close_after_flush", "true");
        assert!(matches!(
            loaded,
            Ok(Loaded {
                recovered: None,
                ..
            })
        ));
        assert!(
            load_settings_from(dir.path())
                .value
                .cleaning
                .close_after_flush
        );
        let before = fs::read(dir.path().join(SETTINGS_FILE)).unwrap_or_default();
        assert!(matches!(
            update_settings_in(dir.path(), "general.units", "bits"),
            Err(UpdateError::Set(_))
        ));
        assert_eq!(
            fs::read(dir.path().join(SETTINGS_FILE)).unwrap_or_default(),
            before
        );
    }
}
