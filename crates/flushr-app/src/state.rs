//! The app state behind the Clean view.
//!
//! [`State`] owns everything the view is built from: the rule set, the catalog, the
//! settings, the saved selections and the latest scan. Commands change it through the
//! methods below and read it back with [`State::view`]. It holds no Tauri types, so it is
//! tested with plain folders.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use flushr_clean::Mode;
use flushr_core::catalog::{Catalog, CatalogData, RiskLevel};
use flushr_core::cookies::KeepList;
use flushr_core::rules::{CleanerId, OptionId, RuleSet, Search, custom_cleaner};
use flushr_scan::{CancelToken, OptionRef, ScanReport, ScanRequest, Selection};
use flushr_settings::{Selections, Settings};

use crate::flush::{FlushJob, FlushRecord, Step, line_label};
use crate::projects::{self, Choice, ProjectsInput, ProjectsView};
use crate::scan::ScanUpdate;
use crate::settings_view::{self, HostView, Hosts, SettingsView};
use crate::update::UpdateInfo;
use crate::view::{self, CleanView, Progress, ScanCounts, ViewInput};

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

/// A running scan: finished totals plus the options still in flight.
#[derive(Debug, Clone, Default)]
struct LiveScan {
    /// What the view shows.
    counts: ScanCounts,
    /// Files and bytes of the finished options.
    finished: (u64, u64),
    /// Options in flight with their counts so far, oldest first.
    running: Vec<(CleanerId, OptionId, u64, u64)>,
}

impl LiveScan {
    fn new(total: u32) -> Self {
        Self {
            counts: ScanCounts {
                total,
                ..ScanCounts::default()
            },
            ..Self::default()
        }
    }

    fn apply(&mut self, update: &ScanUpdate) {
        match update {
            ScanUpdate::Started { cleaner, option } => {
                self.running.push((cleaner.clone(), option.clone(), 0, 0));
            }
            ScanUpdate::Counted {
                cleaner,
                option,
                files,
                bytes,
            } => {
                if let Some(entry) = self
                    .running
                    .iter_mut()
                    .find(|(c, o, _, _)| c == cleaner && o == option)
                {
                    entry.2 = *files;
                    entry.3 = *bytes;
                }
            }
            ScanUpdate::Finished {
                cleaner,
                option,
                files,
                bytes,
            } => {
                self.running
                    .retain(|(c, o, _, _)| !(c == cleaner && o == option));
                self.finished.0 = self.finished.0.saturating_add(*files);
                self.finished.1 = self.finished.1.saturating_add(*bytes);
                self.counts.done = self.counts.done.saturating_add(1).min(self.counts.total);
            }
            ScanUpdate::Indexing { volume } => self.counts.indexing = Some(volume.clone()),
            ScanUpdate::Indexed => self.counts.indexing = None,
            ScanUpdate::Quiet => return,
        }
        let (files, bytes) = self
            .running
            .iter()
            .fold(self.finished, |(f, b), (_, _, files, bytes)| {
                (f.saturating_add(*files), b.saturating_add(*bytes))
            });
        self.counts.files = files;
        self.counts.bytes = bytes;
        self.counts.current = self
            .running
            .last()
            .map(|(cleaner, option, _, _)| (cleaner.clone(), option.clone()));
    }
}

/// The app state.
#[derive(Debug)]
pub struct State {
    paths: Paths,
    rules: Arc<RuleSet>,
    catalog: Catalog,
    settings: Settings,
    selections: Selections,
    report: Option<Arc<ScanReport>>,
    installed: Option<BTreeSet<CleanerId>>,
    scanning: Option<(CancelToken, LiveScan)>,
    scanned_ms: Option<u64>,
    scanned_at: Option<u64>,
    elevated: bool,
    running: BTreeMap<CleanerId, String>,
    flush: Option<FlushRecord>,
    hosts: Hosts,
    error: Option<String>,
    update: Option<UpdateInfo>,
    /// Project artifacts switched by hand, by folder; kept until flushr closes.
    project_overrides: HashMap<PathBuf, bool>,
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
            installed: None,
            scanning: None,
            scanned_ms: None,
            scanned_at: None,
            elevated,
            running: BTreeMap::new(),
            flush: None,
            hosts: Hosts::new(),
            error: problems.into_iter().next(),
            update: None,
            project_overrides: HashMap::new(),
        }
    }

    /// The Clean view as of now.
    #[must_use]
    pub fn view(&self) -> CleanView {
        view::build(&ViewInput {
            catalog: &self.catalog,
            selections: &self.selections,
            settings: &self.settings,
            report: self.report.as_deref(),
            installed: self.installed.as_ref(),
            scanning: self.scanning.as_ref().map(|(_, live)| &live.counts),
            scanned_ms: self.scanned_ms,
            scanned_at: self.scanned_at,
            elevated: self.elevated,
            running: &self.running,
            flush: self.flush.as_ref(),
            error: self.error.as_deref(),
            update: self.update.as_ref().map(|update| update.version.as_str()),
            choice: self.choice(),
        })
    }

    /// How project artifacts are chosen as of now.
    fn choice(&self) -> Choice<'_> {
        Choice {
            idle_days: self.settings.cleaning.project_idle_days,
            now: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_secs()),
            overrides: &self.project_overrides,
        }
    }

    /// The Projects view as of now.
    #[must_use]
    pub fn projects_view(&self) -> ProjectsView {
        let selection = self
            .catalog
            .source(projects::SOURCE)
            .map(|source| view::selection_of(source, &self.selections))
            .unwrap_or_default();
        let roots = flushr_clean::Session::current()
            .project_roots(&self.settings.cleaning.project_roots)
            .roots;
        projects::build(&ProjectsInput {
            catalog: &self.catalog,
            selection: &selection,
            report: self.report.as_deref(),
            choice: self.choice(),
            search_roots: &roots,
            configured: &self.settings.cleaning.project_roots,
            units: self.settings.general.units,
        })
    }

    /// Puts every artifact of the project at `path` on the receipt, or takes them off.
    ///
    /// # Errors
    ///
    /// Returns a message when a flush runs or the last scan found no such project.
    pub fn set_project(&mut self, path: &str, on: bool) -> Result<(), String> {
        self.leave_flush()?;
        let report = self
            .report
            .as_deref()
            .ok_or_else(|| "scan first".to_owned())?;
        let folders: Vec<PathBuf> = projects::artifacts_of(report, Path::new(path))
            .into_iter()
            .map(|artifact| artifact.path.clone())
            .collect();
        if folders.is_empty() {
            return Err(format!("no project at `{path}`"));
        }
        for folder in folders {
            self.project_overrides.insert(folder, on);
        }
        Ok(())
    }

    /// Puts one project artifact on the receipt, or takes it off.
    ///
    /// # Errors
    ///
    /// Returns a message when a flush runs or the last scan found no such artifact.
    pub fn set_artifact(&mut self, path: &str, on: bool) -> Result<(), String> {
        self.leave_flush()?;
        let report = self
            .report
            .as_deref()
            .ok_or_else(|| "scan first".to_owned())?;
        if !projects::is_artifact(report, Path::new(path)) {
            return Err(format!("no project folder at `{path}`"));
        }
        self.project_overrides.insert(PathBuf::from(path), on);
        Ok(())
    }

    /// Adds a folder to look for projects in (instead of every fixed drive). Returns
    /// whether the caller should rescan.
    ///
    /// # Errors
    ///
    /// Returns a message when the path is not absolute or a scan runs.
    pub fn add_project_root(&mut self, path: &str) -> Result<bool, String> {
        let mut roots = self.settings.cleaning.project_roots.clone();
        roots.push(path.to_owned());
        self.set_setting("cleaning.project_roots", &toml_list(&roots))
    }

    /// Stops looking for projects in a folder; with none left, every fixed drive is searched.
    /// Returns whether the caller should rescan.
    ///
    /// # Errors
    ///
    /// Returns a message when a scan runs.
    pub fn remove_project_root(&mut self, path: &str) -> Result<bool, String> {
        let roots: Vec<String> = self
            .settings
            .cleaning
            .project_roots
            .iter()
            .filter(|known| !known.eq_ignore_ascii_case(path))
            .cloned()
            .collect();
        self.set_setting("cleaning.project_roots", &toml_list(&roots))
    }

    /// The settings in use.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Records which sources the presence check found installed. A result for rules that were
    /// rebuilt since the check started is dropped.
    pub fn set_installed(&mut self, rules: &Arc<RuleSet>, installed: BTreeSet<CleanerId>) {
        if Arc::ptr_eq(rules, &self.rules) {
            self.installed = Some(installed);
        }
    }

    /// The latest finished scan.
    #[must_use]
    pub fn report(&self) -> Option<&ScanReport> {
        self.report.as_deref()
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
        self.leave_flush()?;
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
        self.leave_flush()?;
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
        self.set_setting("general.theme", theme).map(|_| ())
    }

    /// The Settings screen as of now.
    #[must_use]
    pub fn settings_view(&self) -> SettingsView {
        settings_view::build(
            &self.settings,
            self.paths
                .data
                .as_deref()
                .map(crate::logging::log_dir)
                .as_deref(),
            &self.keep_list(),
            &self.hosts,
            &flushr_clean::ProtectedPaths::for_windows(
                &flushr_clean::Session::current().environment(),
                &flushr_clean::Session::current().user_folders(),
            ),
        )
    }

    /// Changes one setting (`general.theme`, `cleaning.confirm`, …) and saves it. Returns
    /// whether the caller should rescan: the custom locations or the community cleaners
    /// rebuild the sources, and the project folders change what a scan finds.
    ///
    /// # Errors
    ///
    /// Returns a message when the key or value is not valid, or when a scan or flush is
    /// running and the change would rebuild the sources.
    pub fn set_setting(&mut self, key: &str, value: &str) -> Result<bool, String> {
        let mut settings = self.settings.clone();
        settings
            .set(key, value)
            .map_err(|error| error.to_string())?;
        let rebuild = settings.cleaning.custom_locations != self.settings.cleaning.custom_locations
            || settings.updates.community_cleaners != self.settings.updates.community_cleaners;
        let rescan =
            rebuild || settings.cleaning.project_roots != self.settings.cleaning.project_roots;
        if rescan {
            if self.scanning.is_some() {
                return Err("a scan is running".to_owned());
            }
            self.leave_flush()?;
        }
        if let Some(dir) = &self.paths.config
            && let Err(error) = flushr_settings::save_settings_to(dir, &settings)
        {
            self.fail(format!("cannot save the settings: {error}"));
        }
        let debug_changed = settings.advanced.debug_log != self.settings.advanced.debug_log;
        self.settings = settings;
        if debug_changed {
            crate::logging::set_debug(self.settings.advanced.debug_log);
        }
        if rebuild {
            let (rules, catalog) = rules_and_catalog(&self.settings, self.paths.data.as_deref());
            self.rules = Arc::new(rules);
            self.catalog = catalog;
        }
        Ok(rescan)
    }

    /// Adds a custom location (file or folder) and rebuilds the sources.
    ///
    /// # Errors
    ///
    /// Returns a message when the path is not absolute or the sources cannot be rebuilt now.
    pub fn add_location(&mut self, path: &str) -> Result<bool, String> {
        let mut locations = self.settings.cleaning.custom_locations.clone();
        locations.push(path.to_owned());
        self.set_setting("cleaning.custom_locations", &toml_list(&locations))
    }

    /// Removes a custom location and rebuilds the sources.
    ///
    /// # Errors
    ///
    /// Returns a message when the sources cannot be rebuilt now.
    pub fn remove_location(&mut self, path: &str) -> Result<bool, String> {
        let locations: Vec<String> = self
            .settings
            .cleaning
            .custom_locations
            .iter()
            .filter(|known| !known.eq_ignore_ascii_case(path))
            .cloned()
            .collect();
        self.set_setting("cleaning.custom_locations", &toml_list(&locations))
    }

    /// Keeps the cookies of `domain` (and its subdomains) through a flush.
    ///
    /// # Errors
    ///
    /// Returns a message when the domain is not valid or the list cannot be saved.
    pub fn add_site(&mut self, domain: &str) -> Result<(), String> {
        let mut keep = self.keep_list();
        keep.insert(domain).map_err(|error| error.to_string())?;
        self.save_keep_list(&keep)
    }

    /// Stops keeping the cookies of `domain`.
    ///
    /// # Errors
    ///
    /// Returns a message when the list cannot be saved.
    pub fn remove_site(&mut self, domain: &str) -> Result<(), String> {
        let mut keep = self.keep_list();
        keep.remove(domain);
        self.save_keep_list(&keep)
    }

    /// The hosts found in browser cookie databases, marked when the keep list covers them.
    #[must_use]
    pub fn host_rows(&self) -> Vec<HostView> {
        settings_view::host_rows(&self.hosts, &self.keep_list())
    }

    /// Stores the hosts found by [`settings_view::discover_hosts`].
    pub fn set_hosts(&mut self, hosts: Hosts) {
        self.hosts = hosts;
    }

    fn keep_list(&self) -> KeepList {
        self.paths
            .config
            .as_deref()
            .and_then(|dir| flushr_settings::load_keep_list_from(dir).ok())
            .unwrap_or_default()
    }

    fn save_keep_list(&mut self, keep: &KeepList) -> Result<(), String> {
        match &self.paths.config {
            Some(dir) => flushr_settings::save_keep_list_to(dir, keep)
                .map_err(|error| format!("cannot save the cookies to keep: {error}")),
            None => Ok(()),
        }
    }

    /// Starts a scan unless one is running.
    pub fn begin_scan(&mut self) -> Option<ScanJob> {
        if self.scanning.is_some() || self.flushing() {
            return None;
        }
        let (selection, total) = self.scan_selection();
        let total = u32::try_from(total).unwrap_or(u32::MAX);
        let cancel = CancelToken::new();
        self.scanning = Some((cancel.clone(), LiveScan::new(total)));
        self.error = None;
        Some(ScanJob {
            rules: Arc::clone(&self.rules),
            request: ScanRequest {
                selection,
                deep_roots: deep_roots(),
                projects: flushr_clean::Session::current()
                    .project_roots(&self.settings.cleaning.project_roots),
            },
            cancel,
            total,
        })
    }

    /// What a scan measures, and how many options that is: every option except the deep
    /// options the selections leave off (their source off, or the option off). Walking the
    /// deep roots is most of a scan, so a deep option is measured only when it would be
    /// flushed.
    fn scan_selection(&self) -> (Selection, usize) {
        let mut chosen = Vec::new();
        let mut left_out = false;
        for cleaner in &self.rules.cleaners {
            let selection = self
                .catalog
                .source(cleaner.id.as_str())
                .map(|source| (source, view::selection_of(source, &self.selections)));
            for option in &cleaner.options {
                let deep = option
                    .actions
                    .iter()
                    .any(|action| action.search == Some(Search::Deep));
                let off = selection.as_ref().is_none_or(|(source, selection)| {
                    !source.is_on(selection) || !selection.selected.contains(&option.id)
                });
                if deep && off {
                    left_out = true;
                    continue;
                }
                chosen.push(OptionRef {
                    cleaner: cleaner.id.clone(),
                    option: Some(option.id.clone()),
                });
            }
        }
        let total = chosen.len();
        if left_out {
            (Selection::Only(chosen), total)
        } else {
            (Selection::All, total)
        }
    }

    /// Records one step of the running scan; ignored when no scan runs.
    pub fn scan_update(&mut self, update: &ScanUpdate) {
        if let Some((_, live)) = self.scanning.as_mut() {
            live.apply(update);
        }
    }

    /// Progress of the running scan, if any.
    #[must_use]
    pub fn scan_progress(&self) -> Option<Progress> {
        let (_, live) = self.scanning.as_ref()?;
        Some(Progress::new(
            &live.counts,
            &self.catalog,
            self.settings.general.units,
        ))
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
        if let Some(flush) = self.flush.as_mut()
            && flush.finished
            && !flush.dry_run
        {
            flush.left = Some(report.total_bytes().0);
        }
        self.report = Some(Arc::new(report));
        self.scanned_ms = Some(elapsed_ms);
        self.scanned_at = Some(finished_at);
        self.running = running;
    }

    /// Stores the applications that run now, found again without a scan. It is ignored
    /// before the first scan and while a scan or flush runs (those check for themselves).
    /// Returns whether the notices changed.
    pub fn refresh_running(&mut self, running: BTreeMap<CleanerId, String>) -> bool {
        if self.report.is_none() || self.scanning.is_some() || self.flushing() {
            return false;
        }
        if running == self.running {
            return false;
        }
        self.running = running;
        true
    }

    /// Whether a flush is running.
    #[must_use]
    pub fn flushing(&self) -> bool {
        self.flush.as_ref().is_some_and(|flush| !flush.finished)
    }

    /// Starts a flush of everything the receipt selects, unless a scan or flush runs.
    ///
    /// A receipt with an irreversible option needs `confirmed` (a dry run never does).
    ///
    /// # Errors
    ///
    /// Returns a message when the flush cannot start or is not confirmed.
    pub fn begin_flush(&mut self, dry_run: bool, confirmed: bool) -> Result<FlushJob, String> {
        let Some(report) = &self.report else {
            return Err("scan first".to_owned());
        };
        let present = report.present_cleaners();
        let mut refs = Vec::new();
        for source in self.catalog.visible(
            |id| present.contains(id),
            self.settings.cleaning.only_installed,
        ) {
            let selection = view::selection_of(source, &self.selections);
            if !source.is_on(&selection) {
                continue;
            }
            for option in &source.options {
                if option.supported && selection.selected.contains(&option.id) {
                    refs.push(OptionRef {
                        cleaner: source.id.clone(),
                        option: Some(option.id.clone()),
                    });
                }
            }
        }
        self.start_job(refs, dry_run, confirmed)
    }

    /// Runs again what the last flush skipped or could not remove.
    ///
    /// # Errors
    ///
    /// Returns a message when nothing is left to retry, a scan or flush runs, or an
    /// irreversible option is not `confirmed`.
    pub fn retry_flush(&mut self, confirmed: bool) -> Result<FlushJob, String> {
        let refs = match &self.flush {
            Some(flush) if flush.finished && !flush.retry.is_empty() => flush.retry.clone(),
            _ => return Err("nothing to retry".to_owned()),
        };
        self.start_job(refs, false, confirmed)
    }

    fn start_job(
        &mut self,
        refs: Vec<OptionRef>,
        dry_run: bool,
        confirmed: bool,
    ) -> Result<FlushJob, String> {
        if self.scanning.is_some() {
            return Err("a scan is running".to_owned());
        }
        if self.flushing() {
            return Err("a flush is already running".to_owned());
        }
        let Some(report) = &self.report else {
            return Err("scan first".to_owned());
        };
        // Project artifacts the owner did not choose leave the report, so the flush cannot
        // reach them.
        let report = if refs
            .iter()
            .any(|item| item.cleaner.as_str() == projects::SOURCE)
        {
            Arc::new(projects::effective(report, &self.choice()))
        } else {
            Arc::clone(report)
        };
        let mut chosen = Vec::new();
        let mut risky = false;
        let mut labels = BTreeMap::new();
        for item in refs {
            let Some(option_id) = item.option.clone() else {
                continue;
            };
            let found = report.options.iter().any(|scanned| {
                scanned.cleaner == item.cleaner
                    && scanned.option == option_id
                    && !scanned.items.is_empty()
            });
            let Some(source) = self.catalog.source(item.cleaner.as_str()) else {
                continue;
            };
            let Some(option) = source.option(option_id.as_str()) else {
                continue;
            };
            if !found {
                continue;
            }
            risky |= option
                .risk
                .is_some_and(|risk| risk.level == RiskLevel::Danger);
            labels.insert(
                (item.cleaner.clone(), option_id.clone()),
                line_label(&source.label, &option.label, source.options.len() == 1),
            );
            chosen.push(item);
        }
        if chosen.is_empty() {
            return Err("nothing to flush".to_owned());
        }
        if risky && !confirmed && !dry_run {
            return Err("this flush includes irreversible items and needs confirmation".to_owned());
        }
        let keep = match &self.paths.config {
            Some(dir) => flushr_settings::load_keep_list_from(dir).map_err(|e| e.to_string()),
            None => Ok(KeepList::new()),
        };
        let cancel = CancelToken::new();
        self.flush = Some(FlushRecord::new(dry_run, cancel.clone()));
        self.error = None;
        Ok(FlushJob {
            rules: Arc::clone(&self.rules),
            report,
            selection: Selection::Only(chosen),
            mode: if dry_run { Mode::DryRun } else { Mode::Execute },
            cancel,
            keep,
            labels,
        })
    }

    /// Records one step of the running flush.
    pub fn flush_step(&mut self, elapsed_ms: u64, step: Step) {
        if let Some(flush) = self.flush.as_mut() {
            flush.apply(elapsed_ms, step);
        }
    }

    /// Closes the running flush with what the engine reported.
    pub fn finish_flush(
        &mut self,
        report: &flushr_clean::FlushReport,
        elapsed_ms: u64,
        finished_at: u64,
    ) {
        if let Some(flush) = self.flush.as_mut() {
            flush.finish(report, elapsed_ms, finished_at);
        }
    }

    /// Drops a flush that could not start its thread and shows why.
    pub fn abort_flush(&mut self, message: String) {
        self.flush = None;
        self.fail(message);
    }

    /// Cancels the running flush at its next item.
    pub fn cancel_flush(&self) {
        if let Some(flush) = self.flush.as_ref().filter(|flush| !flush.finished) {
            flush.cancel.cancel();
        }
    }

    /// Leaves a finished flush and returns to the Clean view. A running flush stays.
    pub fn dismiss_flush(&mut self) {
        if self.flush.as_ref().is_some_and(|flush| flush.finished) {
            self.flush = None;
        }
    }

    /// Selections change the receipt: refused while flushing, and a finished flush closes.
    fn leave_flush(&mut self) -> Result<(), String> {
        if self.flushing() {
            return Err("a flush is running".to_owned());
        }
        self.dismiss_flush();
        Ok(())
    }

    /// Remembers a newer version so the view can offer it.
    pub fn set_update(&mut self, update: UpdateInfo) {
        self.update = Some(update);
    }

    /// Whether the owner wants the beta channel.
    #[must_use]
    pub fn beta_channel(&self) -> bool {
        self.settings.updates.beta
    }

    /// Whether the update check is on.
    #[must_use]
    pub fn checks_for_updates(&self) -> bool {
        self.settings.updates.check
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

/// A TOML array of strings: `["C:\\Logs", "D:\\obj"]`.
fn toml_list(items: &[String]) -> String {
    let quoted: Vec<String> = items
        .iter()
        .map(|item| format!("\"{}\"", item.replace('\\', "\\\\").replace('"', "\\\"")))
        .collect();
    format!("[{}]", quoted.join(", "))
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

/// Deep scan roots: the user profile.
fn deep_roots() -> Vec<PathBuf> {
    flushr_clean::Session::current()
        .home()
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
    fn starts_idle_with_shipped_sources() {
        let dir = tempfile::tempdir().unwrap();
        let state = state(dir.path());
        assert!(state.rules().cleaner("google_chrome").is_some());
        assert_eq!(state.view().state, ViewState::Idle);
    }

    #[test]
    fn a_cancelled_first_scan_returns_to_idle() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        assert!(state.begin_scan().is_some());
        assert_eq!(state.view().state, ViewState::Scanning);
        let cancelled = ScanReport {
            cancelled: true,
            ..ScanReport::default()
        };
        state.finish_scan(cancelled, 0, 1, BTreeMap::new());
        assert_eq!(state.view().state, ViewState::Idle);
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
    fn settings_apply_save_and_reject_bad_values() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = state(dir.path());
        assert!(
            !first
                .set_setting("cleaning.close_after_flush", "true")
                .unwrap()
        );
        assert!(first.set_setting("cleaning.confirm", "maybe").is_err());
        assert!(first.set_setting("nope.key", "1").is_err());
        let again = state(dir.path());
        assert!(again.settings_view().cleaning.close_after_flush);
        assert_eq!(again.settings_view().cleaning.confirm, "hold");
    }

    #[test]
    fn debug_log_applies_without_a_rescan_and_names_the_log_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = State::load(
            Paths {
                config: Some(dir.path().to_path_buf()),
                data: Some(dir.path().join("data")),
            },
            false,
        );
        assert!(!state.set_setting("advanced.debug_log", "true").unwrap());
        let view = state.settings_view();
        assert!(view.advanced.debug_log);
        assert_eq!(
            view.advanced.log_dir.as_deref(),
            Some(
                dir.path()
                    .join("data")
                    .join("logs")
                    .display()
                    .to_string()
                    .as_str()
            )
        );
    }

    #[test]
    fn custom_locations_rebuild_the_sources() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        assert!(state.rules().cleaner("custom").is_none());
        let path = dir.path().join("obj").display().to_string();
        assert!(state.add_location(&path).unwrap());
        assert!(state.rules().cleaner("custom").is_some());
        assert_eq!(state.settings_view().locations.len(), 1);
        assert!(state.add_location("relative\\path").is_err());
        assert!(state.remove_location(&path.to_uppercase()).unwrap());
        assert!(state.rules().cleaner("custom").is_none());
        assert_eq!(state.settings_view().locations.len(), 0);
    }

    #[test]
    fn rebuilding_waits_for_a_running_scan() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        state.begin_scan().unwrap();
        let path = dir.path().join("obj").display().to_string();
        assert!(state.add_location(&path).is_err());
        assert!(
            state
                .set_setting("cleaning.close_after_flush", "true")
                .is_ok()
        );
    }

    #[test]
    fn sites_are_kept_normalized_and_saved() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = state(dir.path());
        first.add_site("GitHub.com").unwrap();
        first.add_site("https://proton.me").unwrap_err();
        first.add_site("google.com").unwrap();
        first.remove_site("google.com").unwrap();
        let again = state(dir.path());
        let sites: Vec<String> = again
            .settings_view()
            .sites
            .into_iter()
            .map(|site| site.domain)
            .collect();
        assert_eq!(sites, ["github.com"]);
    }

    #[test]
    fn a_found_update_becomes_a_notice_with_an_install_action() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        assert_eq!(state.view().notices.len(), 0);
        state.set_update(UpdateInfo {
            version: "0.2.0".to_owned(),
        });
        let notices = state.view().notices;
        assert_eq!(notices[0].kind, crate::view::NoticeKind::Update);
        assert_eq!(notices[0].message, "flushr 0.2.0 is available.");
        assert_eq!(notices[0].action.as_deref(), Some("Install and restart"));
    }

    #[test]
    fn update_checks_follow_the_settings() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        assert!(state.checks_for_updates());
        assert!(!state.beta_channel());
        state.set_setting("updates.check", "false").unwrap();
        state.set_setting("updates.beta", "true").unwrap();
        assert!(!state.checks_for_updates());
        assert!(state.beta_channel());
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

    fn found(cleaner: &str, option: &str) -> flushr_scan::OptionScan {
        let item = flushr_scan::Item {
            target: flushr_scan::Target::Path {
                path: format!(r"C:\x\{cleaner}\{option}.tmp").into(),
            },
            kind: flushr_scan::ItemKind::File,
            bytes: 10,
            operation: flushr_scan::Operation::Delete,
        };
        flushr_scan::OptionScan {
            cleaner: CleanerId::new(cleaner),
            option: OptionId::new(option),
            status: flushr_scan::OptionStatus::Complete,
            artifacts: Vec::new(),
            items: vec![item],
            files: 1,
            bytes: flushr_core::size::ByteSize(10),
        }
    }

    /// A state that has scanned chrome's cache and the Recycle Bin (never flushes anything).
    fn scanned(dir: &Path) -> State {
        let mut state = state(dir);
        state.finish_scan(
            ScanReport {
                options: vec![
                    found("google_chrome", "cache"),
                    found("system", "recycle_bin"),
                ],
                ..ScanReport::default()
            },
            5,
            10,
            BTreeMap::new(),
        );
        state.set_source("system", false).unwrap();
        state.set_option("google_chrome", "cache", true).unwrap();
        state
    }

    fn artifact_scan(folders: &[(&str, u64)]) -> flushr_scan::OptionScan {
        let artifacts: Vec<flushr_scan::Artifact> = folders
            .iter()
            .map(|(folder, last_activity)| flushr_scan::Artifact {
                path: format!(r"C:\code\{folder}\node_modules").into(),
                project: format!(r"C:\code\{folder}").into(),
                files: 1,
                bytes: flushr_core::size::ByteSize(10),
                last_activity: Some(*last_activity),
            })
            .collect();
        flushr_scan::OptionScan {
            cleaner: CleanerId::new("projects"),
            option: OptionId::new("node_modules"),
            status: flushr_scan::OptionStatus::Complete,
            items: artifacts
                .iter()
                .map(|artifact| flushr_scan::Item {
                    target: flushr_scan::Target::Path {
                        path: artifact.path.join("index.js"),
                    },
                    kind: flushr_scan::ItemKind::File,
                    bytes: 10,
                    operation: flushr_scan::Operation::Delete,
                })
                .collect(),
            files: 2,
            bytes: flushr_core::size::ByteSize(20),
            artifacts,
        }
    }

    #[test]
    fn only_chosen_project_artifacts_reach_the_flush() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        state.finish_scan(
            ScanReport {
                options: vec![artifact_scan(&[("old", 0), ("busy", now)])],
                ..ScanReport::default()
            },
            5,
            10,
            BTreeMap::new(),
        );
        // The idle project is chosen, the active one is not.
        let projects = state.projects_view();
        assert_eq!((projects.project_count, projects.idle_count), (2, 1));
        assert_eq!(state.view().total.bytes, 10.0);
        let row = state
            .view()
            .sources
            .into_iter()
            .find(|s| s.id == "projects");
        let row = row.unwrap();
        assert!(row.drill);
        assert_eq!(row.detail, "1 of 2 projects on");

        assert!(state.set_artifact(r"C:\code\nowhere", true).is_err());
        state
            .set_artifact(r"C:\code\busy\node_modules", true)
            .unwrap();
        state.set_project(r"C:\code\old", false).unwrap();
        assert_eq!(state.view().total.bytes, 10.0);

        let job = state.begin_flush(true, false).unwrap();
        let narrowed = job
            .report
            .options
            .iter()
            .find(|option| option.cleaner.as_str() == "projects")
            .unwrap();
        assert_eq!(narrowed.artifacts.len(), 1);
        assert_eq!(narrowed.items.len(), 1);
        assert!(match &narrowed.items[0].target {
            flushr_scan::Target::Path { path } => path.starts_with(r"C:\code\busy"),
            _ => false,
        });
    }

    #[test]
    fn project_folders_and_idle_days_are_settings() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        assert!(state.add_project_root(r"D:\src").unwrap());
        assert_eq!(state.projects_view().roots_label, r"D:\src");
        assert!(state.remove_project_root(r"d:\SRC").unwrap());
        assert_eq!(state.projects_view().roots_label, "All fixed drives");
        assert!(
            !state
                .set_setting("cleaning.project_idle_days", "90")
                .unwrap()
        );
        assert_eq!(state.projects_view().idle_days, 90);
        assert!(state.add_project_root("relative").is_err());
    }

    #[test]
    fn flushing_needs_a_scan_and_runs_one_job_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let mut fresh = state(dir.path());
        assert_eq!(fresh.begin_flush(false, false).unwrap_err(), "scan first");

        let mut state = scanned(dir.path());
        let job = state.begin_flush(false, false).unwrap();
        assert_eq!(job.mode, Mode::Execute);
        assert!(state.flushing());
        assert_eq!(state.view().state, view::ViewState::Flushing);
        assert!(state.begin_flush(false, false).is_err());
        assert!(state.begin_scan().is_none());
        assert!(state.set_source("firefox", true).is_err());
        state.cancel_flush();
        assert!(job.cancel.is_cancelled());
    }

    #[test]
    fn irreversible_options_need_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = scanned(dir.path());
        state.set_option("system", "recycle_bin", true).unwrap();
        let error = state.begin_flush(false, false).unwrap_err();
        assert!(error.contains("confirmation"), "{error}");
        assert!(!state.flushing());
        assert!(state.begin_flush(true, false).is_ok());
        state.abort_flush("stop".to_owned());
        assert!(state.begin_flush(false, true).is_ok());
    }

    #[test]
    fn a_finished_flush_closes_when_the_receipt_changes() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = scanned(dir.path());
        state.begin_flush(false, false).unwrap();
        state.finish_flush(&flushr_clean::FlushReport::default(), 100, 20);
        assert!(!state.flushing());
        assert_eq!(state.view().state, view::ViewState::Done);
        assert!(state.retry_flush(false).is_err());
        state.set_option("google_chrome", "cache", false).unwrap();
        assert_ne!(state.view().state, view::ViewState::Done);
    }

    #[test]
    fn deep_options_that_are_off_are_not_scanned() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        let leftovers = CleanerId::new("leftovers");
        let deep_in = |state: &State, selection: &Selection| {
            state
                .rules()
                .cleaner("leftovers")
                .unwrap()
                .options
                .iter()
                .filter(|option| selection.includes(&leftovers, &option.id))
                .count()
        };
        let chrome = || ScanReport {
            options: vec![flushr_scan::OptionScan {
                cleaner: CleanerId::new("google_chrome"),
                option: OptionId::new("cache"),
                status: flushr_scan::OptionStatus::Complete,
                artifacts: Vec::new(),
                items: Vec::new(),
                files: 0,
                bytes: flushr_core::size::ByteSize(0),
            }],
            ..ScanReport::default()
        };

        // Leftover files are on by default, with no Expert mode in the way.
        let job = state.begin_scan().unwrap();
        assert_eq!(deep_in(&state, &job.request.selection), 3);
        state.finish_scan(chrome(), 5, 10, BTreeMap::new());

        // Turned off, the scan leaves the deep walk out and measures the rest.
        state.set_source("leftovers", false).unwrap();
        let job = state.begin_scan().unwrap();
        assert_eq!(deep_in(&state, &job.request.selection), 0);
        assert!(
            job.request
                .selection
                .includes(&CleanerId::new("google_chrome"), &OptionId::new("cache"))
        );
        state.finish_scan(chrome(), 5, 10, BTreeMap::new());

        // Its row stays listed, unmeasured.
        let view = state.view();
        let row = view.sources.iter().find(|s| s.id == "leftovers").unwrap();
        assert!(row.detail.ends_with("not scanned"), "{}", row.detail);
        assert_eq!(row.size.text, "—");
        assert!(row.options.iter().all(|option| option.size.text == "—"));

        // Turned on again, the next scan measures it.
        state.set_source("leftovers", true).unwrap();
        let job = state.begin_scan().unwrap();
        assert_eq!(deep_in(&state, &job.request.selection), 3);
    }

    #[test]
    fn progress_names_the_volume_being_indexed() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        let _job = state.begin_scan().unwrap();
        state.scan_update(&ScanUpdate::Indexing {
            volume: "C:".to_owned(),
        });
        let (cleaner, option) = (CleanerId::new("google_chrome"), OptionId::new("cache"));
        state.scan_update(&ScanUpdate::Started {
            cleaner: cleaner.clone(),
            option: option.clone(),
        });
        let reading = state.scan_progress().unwrap();
        assert_eq!(reading.indexing.as_deref(), Some("C:"));
        assert!(
            reading.sentence.starts_with("Reading "),
            "{}",
            reading.sentence
        );
        state.scan_update(&ScanUpdate::Finished {
            cleaner,
            option,
            files: 312,
            bytes: 100,
        });
        let indexing = state.scan_progress().unwrap();
        assert_eq!(indexing.sentence, "Indexing C: so folders read faster…");
        assert_eq!(
            indexing.status,
            format!(
                "Scanning · indexing C: · 1 of {} options · 312 files",
                indexing.total
            )
        );
        state.scan_update(&ScanUpdate::Indexed);
        let done = state.scan_progress().unwrap();
        assert_eq!(done.indexing, None);
        assert_eq!(done.sentence, "Measuring what can go…");
        assert!(
            done.status.starts_with("Scanning · 1 of "),
            "{}",
            done.status
        );
    }

    #[test]
    fn one_scan_at_a_time_and_cancel_keeps_results() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        let job = state.begin_scan().unwrap();
        assert!(state.begin_scan().is_none());
        let (cleaner, option) = (CleanerId::new("google_chrome"), OptionId::new("cache"));
        state.scan_update(&ScanUpdate::Started {
            cleaner: cleaner.clone(),
            option: option.clone(),
        });
        state.scan_update(&ScanUpdate::Counted {
            cleaner: cleaner.clone(),
            option: option.clone(),
            files: 2,
            bytes: 40,
        });
        let live = state.scan_progress().unwrap();
        assert_eq!((live.done, live.files), (0, 2.0));
        assert_eq!(live.source.as_deref(), Some("google_chrome"));
        assert_eq!(
            live.sentence,
            format!(
                "Reading {} · {} — 2 files so far.",
                live.source_label.as_deref().unwrap(),
                live.option.as_deref().unwrap()
            )
        );
        state.scan_update(&ScanUpdate::Finished {
            cleaner,
            option,
            files: 3,
            bytes: 100,
        });
        let counts = state.scan_progress().unwrap();
        assert_eq!((counts.done, counts.files), (1, 3.0));
        assert_eq!(counts.source, None);
        assert_eq!(counts.sentence, "Measuring what can go…");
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

    #[test]
    fn running_notices_follow_the_applications_that_run_now() {
        let dir = tempfile::tempdir().unwrap();
        let mut state = state(dir.path());
        let chrome_running = || {
            BTreeMap::from([(
                CleanerId::new("google_chrome"),
                "chrome.exe is running".to_owned(),
            )])
        };
        let skipped = |state: &State| {
            state
                .view()
                .notices
                .iter()
                .filter(|notice| notice.tag == "SKIPPED")
                .count()
        };

        // Before the first scan there is nothing to keep in step.
        assert!(!state.refresh_running(chrome_running()));

        state.begin_scan().unwrap();
        // A scan checks for itself.
        assert!(!state.refresh_running(chrome_running()));
        state.finish_scan(ScanReport::default(), 5, 10, chrome_running());
        assert_eq!(skipped(&state), 1);

        // The same applications change nothing.
        assert!(!state.refresh_running(chrome_running()));
        // Chrome closed: its notice goes without a scan.
        assert!(state.refresh_running(BTreeMap::new()));
        assert_eq!(skipped(&state), 0);
        // Started again: it comes back.
        assert!(state.refresh_running(chrome_running()));
        assert_eq!(skipped(&state), 1);
    }
}
