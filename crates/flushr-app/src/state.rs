//! The app state behind the Clean view.
//!
//! [`State`] owns everything the view is built from: the rule set, the catalog, the
//! settings, the saved selections and the latest scan. Commands change it through the
//! methods below and read it back with [`State::view`]. It holds no Tauri types, so it is
//! tested with plain folders.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flushr_core::catalog::{Catalog, CatalogData};
use flushr_core::rules::{CleanerId, OptionId, RuleSet, custom_cleaner};
use flushr_scan::{CancelToken, ScanReport, ScanRequest, Selection};
use flushr_settings::{Selections, Settings};

use crate::view::{self, CleanView, ScanCounts, ViewInput};

/// Where the state reads and saves its files.
#[derive(Debug, Clone, Default)]
pub struct Paths {
    /// Settings folder (`settings.toml`, `selections.json`); `None` keeps changes in memory.
    pub config: Option<PathBuf>,
    /// Data folder (stored winapp2.ini); `None` means no community sources.
    pub data: Option<PathBuf>,
}

impl Paths {
    /// The per-user folders, honouring `FLUSHR_CONFIG_DIR` and `FLUSHR_DATA_DIR`.
    #[must_use]
    pub fn from_system() -> Self {
        Self {
            config: flushr_settings::config_dir().ok(),
            data: flushr_settings::data_dir().ok(),
        }
    }
}

/// A scan to run on a background thread, handed out by [`State::begin_scan`].
#[derive(Debug, Clone)]
pub struct ScanJob {
    /// Rules to scan with.
    pub rules: Arc<RuleSet>,
    /// What to scan.
    pub request: ScanRequest,
    /// Cancels the scan.
    pub cancel: CancelToken,
    /// Options in the scan.
    pub total: u32,
}

/// The app state.
#[derive(Debug)]
pub struct State {
    paths: Paths,
    rules: Arc<RuleSet>,
    catalog: Catalog,
    settings: Settings,
    selections: Selections,
    report: Option<ScanReport>,
    scanning: Option<(CancelToken, ScanCounts)>,
    scanned_ms: Option<u64>,
    scanned_at: Option<u64>,
    elevated: bool,
    running: BTreeMap<CleanerId, String>,
    error: Option<String>,
}

impl State {
    /// Loads settings, selections, rules and catalog. Damaged files fall back to defaults
    /// (their backups are kept by `flushr-settings`) and the reason shows in the status bar.
    #[must_use]
    pub fn load(paths: Paths, elevated: bool) -> Self {
        let mut problems = Vec::new();
        let settings = match &paths.config {
            Some(dir) => {
                let loaded = flushr_settings::load_settings_from(dir);
                problems.extend(loaded.recovered.map(|r| r.to_string()));
                loaded.value
            }
            None => Settings::default(),
        };
        let selections = match &paths.config {
            Some(dir) => {
                let loaded = flushr_settings::load_selections_from(dir);
                problems.extend(loaded.recovered.map(|r| r.to_string()));
                loaded.value
            }
            None => Selections::new(),
        };
        let (rules, catalog) = rules_and_catalog(&settings, paths.data.as_deref());
        for problem in &problems {
            tracing::warn!("{problem}");
        }
        Self {
            paths,
            rules: Arc::new(rules),
            catalog,
            settings,
            selections,
            report: None,
            scanning: None,
            scanned_ms: None,
            scanned_at: None,
            elevated,
            running: BTreeMap::new(),
            error: problems.into_iter().next(),
        }
    }

    /// The Clean view as of now.
    #[must_use]
    pub fn view(&self) -> CleanView {
        view::build(&ViewInput {
            catalog: &self.catalog,
            selections: &self.selections,
            settings: &self.settings,
            report: self.report.as_ref(),
            scanning: self.scanning.as_ref().map(|(_, counts)| *counts),
            scanned_ms: self.scanned_ms,
            scanned_at: self.scanned_at,
            elevated: self.elevated,
            running: &self.running,
            error: self.error.as_deref(),
        })
    }

    /// The settings in use.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The latest finished scan.
    #[must_use]
    pub fn report(&self) -> Option<&ScanReport> {
        self.report.as_ref()
    }

    /// The rules in use.
    #[must_use]
    pub fn rules(&self) -> &Arc<RuleSet> {
        &self.rules
    }

    /// Turns a source row on or off (derived toggle) and saves the selections.
    ///
    /// # Errors
    ///
    /// Returns a message when the source is unknown.
    pub fn set_source(&mut self, source: &str, on: bool) -> Result<(), String> {
        let found = self
            .catalog
            .source(source)
            .ok_or_else(|| format!("unknown source `{source}`"))?;
        let mut selection = view::selection_of(found, &self.selections);
        found.set_row(&mut selection, on);
        self.selections.insert(found.id.clone(), selection);
        self.save_selections();
        Ok(())
    }

    /// Selects or deselects one option and saves the selections. Unsupported options stay
    /// off.
    ///
    /// # Errors
    ///
    /// Returns a message when the source or the option is unknown.
    pub fn set_option(&mut self, source: &str, option: &str, on: bool) -> Result<(), String> {
        let found = self
            .catalog
            .source(source)
            .ok_or_else(|| format!("unknown source `{source}`"))?;
        if found.option(option).is_none() {
            return Err(format!("unknown option `{source}/{option}`"));
        }
        let mut selection = view::selection_of(found, &self.selections);
        found.set_option(&mut selection, &OptionId::new(option), on);
        self.selections.insert(found.id.clone(), selection);
        self.save_selections();
        Ok(())
    }

    /// Sets the theme (`system`, `paper` or `ink`) and saves it.
    ///
    /// # Errors
    ///
    /// Returns a message when the value is not a theme.
    pub fn set_theme(&mut self, theme: &str) -> Result<(), String> {
        let mut settings = self.settings.clone();
        settings
            .set("general.theme", theme)
            .map_err(|error| error.to_string())?;
        if let Some(dir) = &self.paths.config
            && let Err(error) = flushr_settings::save_settings_to(dir, &settings)
        {
            self.fail(format!("cannot save the settings: {error}"));
        }
        self.settings = settings;
        Ok(())
    }

    /// Starts a scan unless one is running.
    pub fn begin_scan(&mut self) -> Option<ScanJob> {
        if self.scanning.is_some() {
            return None;
        }
        let total = self
            .rules
            .cleaners
            .iter()
            .map(|cleaner| cleaner.options.len())
            .sum::<usize>();
        let total = u32::try_from(total).unwrap_or(u32::MAX);
        let cancel = CancelToken::new();
        self.scanning = Some((
            cancel.clone(),
            ScanCounts {
                total,
                ..ScanCounts::default()
            },
        ));
        self.error = None;
        Some(ScanJob {
            rules: Arc::clone(&self.rules),
            request: ScanRequest {
                selection: Selection::All,
                deep_roots: deep_roots(&self.settings),
            },
            cancel,
            total,
        })
    }

    /// Records one finished option of the running scan and returns the counts so far.
    pub fn option_scanned(&mut self, files: u64, bytes: u64) -> Option<ScanCounts> {
        let (_, counts) = self.scanning.as_mut()?;
        counts.done = counts.done.saturating_add(1).min(counts.total);
        counts.files = counts.files.saturating_add(files);
        counts.bytes = counts.bytes.saturating_add(bytes);
        Some(*counts)
    }

    /// Cancels the running scan, if any.
    pub fn cancel_scan(&self) {
        if let Some((cancel, _)) = &self.scanning {
            cancel.cancel();
        }
    }

    /// Stores a finished scan. A cancelled scan keeps the previous results.
    pub fn finish_scan(
        &mut self,
        report: ScanReport,
        elapsed_ms: u64,
        finished_at: u64,
        running: BTreeMap<CleanerId, String>,
    ) {
        self.scanning = None;
        if report.cancelled {
            return;
        }
        self.report = Some(report);
        self.scanned_ms = Some(elapsed_ms);
        self.scanned_at = Some(finished_at);
        self.running = running;
    }

    /// Shows an error in the status bar.
    pub fn fail(&mut self, message: String) {
        tracing::error!("{message}");
        self.error = Some(message);
    }

    fn save_selections(&mut self) {
        if let Some(dir) = &self.paths.config
            && let Err(error) = flushr_settings::save_selections_to(dir, &self.selections)
        {
            self.fail(format!("cannot save the selections: {error}"));
        }
    }
}

/// Shipped rules plus the *Custom* source and, when *Community cleaners* is on, the stored
/// winapp2.ini; and the catalog over them.
fn rules_and_catalog(settings: &Settings, data: Option<&Path>) -> (RuleSet, Catalog) {
    let (mut rules, report) = flushr_cleanerml::load_embedded();
    for issue in &report.issues {
        tracing::warn!("rejected rule: {issue}");
    }
    if let Some(custom) = custom_cleaner(&settings.cleaning.custom_locations) {
        rules.merge(RuleSet {
            cleaners: vec![custom],
        });
    }
    let catalog_data = CatalogData::embedded().unwrap_or_else(|error| {
        tracing::error!("catalog data: {error}");
        CatalogData::default()
    });
    let (mut catalog, issues) = Catalog::build(&rules, &catalog_data);
    for issue in &issues {
        tracing::warn!("catalog: {issue}");
    }
    if let Some(community) = community(settings, data, &rules) {
        catalog.add_community(&community.rules, &community.categories);
        rules.merge(community.rules);
    }
    (rules, catalog)
}

/// The stored winapp2.ini as community rules, when *Community cleaners* is on.
fn community(
    settings: &Settings,
    data: Option<&Path>,
    shipped: &RuleSet,
) -> Option<flushr_winapp2::Community> {
    if !settings.updates.community_cleaners {
        return None;
    }
    let dir = data?.join(flushr_winapp2::store::DIR);
    let stored = match flushr_winapp2::store::read(&dir) {
        Ok(stored) => stored?,
        Err(error) => {
            tracing::warn!("stored winapp2.ini: {error}");
            return None;
        }
    };
    let community = flushr_winapp2::load(&stored.text, shipped);
    if !community.issues.is_empty() {
        tracing::warn!(
            "{} problems in the stored winapp2.ini",
            community.issues.len()
        );
    }
    Some(community)
}

/// Deep scan roots: the user profile in expert mode, none otherwise.
fn deep_roots(settings: &Settings) -> Vec<PathBuf> {
    if !settings.cleaning.expert {
        return Vec::new();
    }
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::view::ViewState;

    fn state(dir: &Path) -> State {
        State::load(
            Paths {
                config: Some(dir.to_path_buf()),
                data: None,
            },
            false,
        )
    }

    #[test]
    fn starts_scanning_with_shipped_sources() {
        let dir = tempfile::tempdir().unwrap();
        let state = state(dir.path());
        assert!(state.rules().cleaner("google_chrome").is_some());
        assert_eq!(state.view().state, ViewState::Scanning);
    }

    #[test]
    fn selection_changes_are_saved_and_reloaded() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = state(dir.path());
        first.set_option("google_chrome", "cookies", true).unwrap();
        first.set_source("firefox", false).unwrap();
        let again = state(dir.path());
        let chrome = again.catalog.source("google_chrome").unwrap();
        let selection = view::selection_of(chrome, &again.selections);
        assert!(selection.selected.contains(&OptionId::new("cookies")));
        let firefox = again.catalog.source("firefox").unwrap();
        assert!(!firefox.is_on(&view::selection_of(firefox, &again.selections)));
    }

    #[test]
    fn unknown_sources_and_options_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        assert!(state.set_source("nope", true).is_err());
        assert!(state.set_option("google_chrome", "nope", true).is_err());
    }

    #[test]
    fn theme_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = state(dir.path());
        first.set_theme("ink").unwrap();
        assert!(first.set_theme("neon").is_err());
        let again = state(dir.path());
        assert_eq!(again.settings().general.theme, flushr_settings::Theme::Ink);
    }

    #[test]
    fn one_scan_at_a_time_and_cancel_keeps_results() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        let job = state.begin_scan().unwrap();
        assert!(state.begin_scan().is_none());
        let counts = state.option_scanned(3, 100).unwrap();
        assert_eq!((counts.done, counts.files, counts.bytes), (1, 3, 100));
        state.finish_scan(ScanReport::default(), 5, 10, BTreeMap::new());
        assert!(state.report().is_some());
        let job2 = state.begin_scan().unwrap();
        job2.cancel.cancel();
        let cancelled = ScanReport {
            cancelled: true,
            ..ScanReport::default()
        };
        state.finish_scan(cancelled, 5, 20, BTreeMap::new());
        assert_eq!(state.scanned_at, Some(10));
        assert!(job.total > 0);
    }
}
