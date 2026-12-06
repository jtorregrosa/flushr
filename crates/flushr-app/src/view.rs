//! The Clean view model.
//!
//! [`build`] turns the catalog, the saved selections and the latest scan into a
//! [`CleanView`]: everything the UI draws, with sizes already formatted in the configured
//! units. It is a pure function with no Tauri types, so it is tested like any other code.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use flushr_core::catalog::{Catalog, Category, Risk, RiskLevel, Source, SourceSelection};
use flushr_core::rules::{CleanerId, NativeCommand, OptionId};
use flushr_core::size::{ByteSize, Units};
use flushr_scan::{Holder, OptionStatus, ScanReport};
use flushr_settings::{Confirm, Selections, Settings, Theme};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::flush::{FlushRecord, Line, LineState};
use crate::projects::{self, Choice};

/// A size in bytes with its formatted forms.
///
/// Bytes cross the IPC boundary as `f64` (exact up to 2^53, about 8 PiB).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Size {
    /// Number of bytes.
    pub bytes: f64,
    /// Full text, e.g. `9.47 GiB`.
    pub text: String,
    /// Number part, e.g. `9.47`.
    pub value: String,
    /// Unit part, e.g. `GiB`.
    pub unit: String,
}

impl Size {
    /// A size not measured yet (no scan has run): shown as `—`.
    #[must_use]
    pub fn unknown() -> Self {
        Self {
            bytes: 0.0,
            text: "—".to_owned(),
            value: "—".to_owned(),
            unit: String::new(),
        }
    }

    /// Formats `bytes` in `units`.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        reason = "display value; exact below 2^53"
    )]
    pub fn new(bytes: u64, units: Units) -> Self {
        let text = ByteSize(bytes).display(units).to_string();
        let (value, unit) = text
            .rsplit_once(' ')
            .map_or((text.clone(), String::new()), |(v, u)| {
                (v.to_owned(), u.to_owned())
            });
        Self {
            bytes: bytes as f64,
            text,
            value,
            unit,
        }
    }
}

/// Which layout the Clean view shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum ViewState {
    /// No scan has run yet and none is running: the owner decides when to measure.
    Idle,
    /// A scan is running.
    Scanning,
    /// Nothing is selected or nothing was found.
    Empty,
    /// Something can be flushed.
    Ready,
    /// A flush is running.
    Flushing,
    /// The last flush finished cleanly.
    Done,
    /// The last flush left sources out or failed items.
    Error,
}

/// Status bar state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum StatusKind {
    /// Idle.
    Ready,
    /// Working.
    Busy,
    /// Something went wrong.
    Error,
}

/// The status bar line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Dot colour.
    pub kind: StatusKind,
    /// Message text.
    pub message: String,
}

/// A risk tag as drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RiskView {
    /// Tag text, e.g. `SIGNS OUT`.
    pub tag: String,
    /// `caution` or `danger`.
    pub level: String,
}

impl From<Risk> for RiskView {
    fn from(risk: Risk) -> Self {
        Self {
            tag: risk.tag.as_str().to_owned(),
            level: risk.level.as_str().to_owned(),
        }
    }
}

/// One option line inside an expanded source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools, reason = "independent view flags")]
pub struct OptionView {
    /// Option id.
    pub id: String,
    /// Label.
    pub label: String,
    /// Switched on.
    pub on: bool,
    /// flushr can act on it.
    pub supported: bool,
    /// Reclaimable size found by the last scan.
    pub size: Size,
    /// Number of items found.
    pub items: f64,
    /// Consequence tag, always shown on option lines.
    pub risk: Option<RiskView>,
    /// Needs administrator rights.
    pub admin: bool,
    /// Warning text from the rules.
    pub warning: Option<String>,
}

/// One source row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SourceView {
    /// Cleaner id.
    pub id: String,
    /// Label.
    pub label: String,
    /// Category name.
    pub category: String,
    /// Derived row toggle.
    pub on: bool,
    /// `N of M on`, or `N items` for single-option sources.
    pub detail: String,
    /// Selected size when on, available size when off.
    pub size: Size,
    /// Most severe tag among selected options.
    pub risk: Option<RiskView>,
    /// Option lines.
    pub options: Vec<OptionView>,
    /// The row opens its own view (Projects) instead of expanding.
    pub drill: bool,
}

/// One category in the spill bar, legend, group headers and receipt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CategoryView {
    /// Category name (`system`, `browsers`, …).
    pub category: String,
    /// Display label.
    pub label: String,
    /// Selected bytes.
    pub selected: Size,
    /// Everything found.
    pub available: Size,
    /// Number of listed sources.
    pub source_count: u32,
}

/// Kind of notice row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum NoticeKind {
    /// Some options need administrator rights.
    Admin,
    /// A source is skipped because its application is running.
    Running,
    /// A newer version of flushr is available.
    Update,
}

/// A notice row above the source list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// What the notice is about.
    pub kind: NoticeKind,
    /// Tag text.
    pub tag: String,
    /// Sentence.
    pub message: String,
    /// Ghost action label, if any.
    pub action: Option<String>,
}

/// A notice for each source the scan could not measure at all because every option is a
/// native command that failed (Docker objects while Docker Desktop is stopped).
fn unavailable(catalog: &Catalog, report: &ScanReport) -> Vec<Notice> {
    let mut failed: BTreeMap<&str, (BTreeSet<&str>, &str)> = BTreeMap::new();
    for issue in &report.issues {
        let Some(option) = &issue.option else {
            continue;
        };
        if NativeCommand::from_command(&issue.path).is_none() {
            continue;
        }
        let entry = failed
            .entry(issue.cleaner.as_str())
            .or_insert_with(|| (BTreeSet::new(), issue.message.as_str()));
        entry.0.insert(option.as_str());
    }
    catalog
        .sources
        .iter()
        .filter_map(|source| {
            let (options, reason) = failed.get(source.id.as_str())?;
            (options.len() == source.options.len()).then(|| Notice {
                kind: NoticeKind::Running,
                tag: "SKIPPED".to_owned(),
                message: format!("{} is left alone: {reason}.", source.label),
                action: None,
            })
        })
        .collect()
}

/// Progress of a running scan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// Options finished.
    pub done: u32,
    /// Options in the scan.
    pub total: u32,
    /// Files found so far.
    pub files: f64,
    /// Bytes found so far.
    pub bytes: Size,
    /// Cleaner id of the source being read, if any.
    pub source: Option<String>,
    /// Name of the source being read.
    pub source_label: Option<String>,
    /// Name of the option being read.
    pub option: Option<String>,
    /// Hero sentence (where the scan is and how many files it found).
    pub sentence: String,
    /// Status bar message.
    pub status: String,
    /// The volume being indexed, such as `C:`, while the scan builds its index.
    pub indexing: Option<String>,
}

/// Everything the Clean view draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanView {
    /// Layout.
    pub state: ViewState,
    /// `iec` or `si`.
    pub units: String,
    /// `system`, `paper` or `ink`.
    pub theme: String,
    /// How risky flushes are confirmed: `hold` or `type`.
    pub confirm: String,
    /// Selected total.
    pub total: Size,
    /// Files in the selection.
    pub total_files: f64,
    /// Sources switched on.
    pub source_count: u32,
    /// Found but not selected.
    pub left_out: Size,
    /// Hero sentence.
    pub sentence: String,
    /// Categories with listed sources, in display order.
    pub categories: Vec<CategoryView>,
    /// Listed sources, grouped by category.
    pub sources: Vec<SourceView>,
    /// Notice rows.
    pub notices: Vec<Notice>,
    /// Status bar.
    pub status: Status,
    /// Duration of the last scan in milliseconds.
    pub scanned_ms: Option<f64>,
    /// When the last scan finished, Unix milliseconds.
    pub scanned_at: Option<f64>,
    /// Running scan progress.
    pub progress: Option<Progress>,
    /// The running or last flush, in the `flushing`, `done` and `error` states.
    pub flush: Option<FlushView>,
}

/// One receipt line of a flush.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FlushLine {
    /// `cleaner/option`.
    pub id: String,
    /// Receipt text, e.g. `Chrome · cache`.
    pub label: String,
    /// Freed once done, planned before.
    pub size: Size,
    /// `pending`, `running`, `done`, `skipped` or `failed`.
    pub state: String,
    /// Why it was skipped or failed.
    pub reason: Option<String>,
}

/// Everything the flush states draw.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FlushView {
    /// Eyebrow text, e.g. `Flushing…`.
    pub eyebrow: String,
    /// Freed so far.
    pub freed: Size,
    /// Unit line next to the figure, e.g. `GiB of 9.47` or `GiB freed`.
    pub unit: String,
    /// Hero sentence.
    pub sentence: String,
    /// Receipt lines in order.
    pub lines: Vec<FlushLine>,
    /// Sources on the receipt.
    pub sources: u32,
    /// Sources that flushed something.
    pub sources_done: u32,
    /// Items removed.
    pub files: f64,
    /// Percent of the plan done.
    pub percent: u32,
    /// Duration, e.g. `4.6 s`.
    pub elapsed: String,
    /// Nothing was changed.
    pub dry_run: bool,
    /// The flush was cancelled.
    pub cancelled: bool,
    /// Problems: skipped sources and failed options.
    pub errors: u32,
    /// When it finished, Unix seconds.
    pub finished_at: Option<f64>,
    /// Retry action text, if a retry makes sense.
    pub retry: Option<String>,
}

/// Scan progress as tracked by the app state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanCounts {
    /// Options finished.
    pub done: u32,
    /// Options in the scan.
    pub total: u32,
    /// Files found so far.
    pub files: u64,
    /// Bytes found so far.
    pub bytes: u64,
    /// The option being read (the most recently started one still running).
    pub current: Option<(CleanerId, OptionId)>,
    /// The volume being indexed, such as `C:`.
    pub indexing: Option<String>,
}

/// What [`build`] reads.
#[derive(Debug, Clone, Copy)]
pub struct ViewInput<'a> {
    /// Source catalog.
    pub catalog: &'a Catalog,
    /// Saved selections.
    pub selections: &'a Selections,
    /// Settings.
    pub settings: &'a Settings,
    /// Last finished scan.
    pub report: Option<&'a ScanReport>,
    /// Sources found installed by the presence check, before any scan; `None` while it runs.
    pub installed: Option<&'a BTreeSet<CleanerId>>,
    /// Running scan, if any.
    pub scanning: Option<&'a ScanCounts>,
    /// Duration of the last scan in milliseconds.
    pub scanned_ms: Option<u64>,
    /// When the last scan finished, Unix milliseconds.
    pub scanned_at: Option<u64>,
    /// The process runs elevated.
    pub elevated: bool,
    /// Sources skipped because their application runs, with the reason.
    pub running: &'a BTreeMap<CleanerId, String>,
    /// The running or last flush.
    pub flush: Option<&'a FlushRecord>,
    /// Last error to show in the status bar.
    pub error: Option<&'a str>,
    /// A newer version found by the update check.
    pub update: Option<&'a str>,
    /// How project artifacts are chosen.
    pub choice: Choice<'a>,
}

/// Whether a holder of shared hard links is on the receipt: its source on, its option
/// selected and, for a project artifact, the artifact chosen.
fn holder_on(input: &ViewInput<'_>, report: &ScanReport, holder: &Holder) -> bool {
    let Some(source) = input.catalog.source(holder.cleaner.as_str()) else {
        return false;
    };
    let selection = selection_of(source, input.selections);
    let option_on = source.is_on(&selection)
        && source
            .options
            .iter()
            .any(|option| option.supported && option.id.as_str() == holder.option.as_str())
        && selection.selected.contains(&holder.option);
    option_on
        && holder.artifact.as_ref().is_none_or(|path| {
            report
                .options
                .iter()
                .filter(|option| option.cleaner == holder.cleaner && option.option == holder.option)
                .flat_map(|option| &option.artifacts)
                .any(|artifact| &artifact.path == path && input.choice.on(artifact))
        })
}

/// The selection of `source`: saved, or its safe defaults.
#[must_use]
pub fn selection_of(source: &Source, selections: &Selections) -> SourceSelection {
    selections
        .get(&source.id)
        .cloned()
        .unwrap_or_else(|| source.default_selection())
}

#[derive(Debug, Clone, Copy, Default)]
struct Found {
    bytes: u64,
    files: u64,
    items: u64,
}

/// Builds the Clean view.
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "one pass over the sources keeps totals consistent"
)]
pub fn build(input: &ViewInput<'_>) -> CleanView {
    let units = input.settings.general.units;
    let mut found: HashMap<(&str, &str), Found> = HashMap::new();
    // Every option the last scan covered; the others (deep options left off) were not scanned.
    let mut covered: HashSet<(&str, &str)> = HashSet::new();
    let mut all_files = 0u64;
    if let Some(report) = input.report {
        for option in &report.options {
            covered.insert((option.cleaner.as_str(), option.option.as_str()));
            if matches!(option.status, OptionStatus::Unsupported { .. }) {
                continue;
            }
            all_files += option.files;
            found.insert(
                (option.cleaner.as_str(), option.option.as_str()),
                Found {
                    bytes: option.bytes.bytes(),
                    files: option.files,
                    items: option.items.len() as u64,
                },
            );
        }
    }

    // Before any scan the presence check says which apps are installed: their rows are
    // listed with unknown sizes so the owner chooses what to measure. Until it answers, the
    // list is empty.
    let scanned = input.report.is_some();
    let not_scanned = |source: &str, option: &str| scanned && !covered.contains(&(source, option));
    // A source with options the scan left out stays listed, so they can be turned on.
    let left_out = |id: &CleanerId| {
        input.catalog.source(id.as_str()).is_some_and(|source| {
            source
                .options
                .iter()
                .any(|option| not_scanned(source.id.as_str(), option.id.as_str()))
        })
    };
    let present = match input.report {
        Some(report) => Some(report.present_cleaners()),
        None => input.installed.cloned(),
    };
    let listed: Vec<&Source> = match &present {
        Some(present) => input.catalog.visible(
            |id| present.contains(id) || left_out(id),
            input.settings.cleaning.only_installed,
        ),
        None => Vec::new(),
    };
    // Project artifacts are chosen one by one: a projects option adds only its chosen ones.
    let projects_selected = input
        .catalog
        .source(projects::SOURCE)
        .map(|source| selection_of(source, input.selections).selected)
        .unwrap_or_default();
    let chosen = input
        .report
        .map(|report| projects::chosen(report, &input.choice, &projects_selected))
        .unwrap_or_default();
    // Hard-linked files whose links several holders share count when every holder is on,
    // on the row of their first holder.
    let mut shared: HashMap<&str, u64> = HashMap::new();
    if let Some(report) = input.report {
        for group in report.reachable_shared(|holder| holder_on(input, report, holder)) {
            if let Some(first) = group.holders.first() {
                let bytes = shared.entry(first.cleaner.as_str()).or_default();
                *bytes = bytes.saturating_add(group.bytes.bytes());
            }
        }
    }
    let measured = |bytes: u64| {
        if scanned {
            Size::new(bytes, units)
        } else {
            Size::unknown()
        }
    };

    let mut sources = Vec::with_capacity(listed.len());
    let mut categories: Vec<(Category, u64, u64, u32)> = Vec::new();
    let (mut total, mut total_files, mut available_all, mut on_count) = (0u64, 0u64, 0u64, 0u32);
    let mut admin_found = false;

    for source in listed {
        let selection = selection_of(source, input.selections);
        let on = source.is_on(&selection);
        let mut options = Vec::with_capacity(source.options.len());
        let (mut selected_bytes, mut selected_files, mut available) = (0u64, 0u64, 0u64);
        let mut row_risk: Option<Risk> = None;
        let mut items_total = 0u64;
        let mut unscanned = 0usize;
        for option in &source.options {
            let unknown = not_scanned(source.id.as_str(), option.id.as_str());
            if unknown && option.supported {
                unscanned += 1;
            }
            let f = found
                .get(&(source.id.as_str(), option.id.as_str()))
                .copied()
                .unwrap_or_default();
            let option_on = option.supported && selection.selected.contains(&option.id);
            if option.supported {
                available += f.bytes;
            }
            items_total += f.items;
            if option.admin && f.items > 0 {
                admin_found = true;
            }
            if option_on {
                let (bytes, files) = if source.id.as_str() == projects::SOURCE {
                    chosen.get(option.id.as_str()).copied().unwrap_or_default()
                } else {
                    (f.bytes, f.files)
                };
                selected_bytes += bytes;
                selected_files += files;
                if let Some(risk) = option.risk
                    && row_risk.is_none_or(|r| risk.level > r.level)
                {
                    row_risk = Some(risk);
                }
            }
            options.push(OptionView {
                id: option.id.as_str().to_owned(),
                label: option.label.clone(),
                on: option_on,
                supported: option.supported,
                size: if unknown {
                    Size::unknown()
                } else {
                    measured(f.bytes)
                },
                items: to_f64(f.items),
                risk: option.risk.map(RiskView::from),
                admin: option.admin,
                warning: option.warning.clone(),
            });
        }
        if on {
            selected_bytes += shared.get(source.id.as_str()).copied().unwrap_or_default();
        }
        let supported = source.options.iter().filter(|o| o.supported).count();
        let drill = source.id.as_str() == projects::SOURCE;
        let project_counts = input
            .report
            .filter(|_| drill)
            .map(|report| projects::counts(report, &selection, &input.choice))
            .filter(|(_, all)| *all > 0);
        let detail = if let Some((on_projects, all)) = project_counts {
            format!("{on_projects} of {all} projects on")
        } else if source.options.len() == 1 && (!scanned || unscanned > 0) {
            "not scanned".to_owned()
        } else if source.options.len() == 1 {
            format!("{} items", group(items_total))
        } else if unscanned > 0 {
            format!("{} · not scanned", source.detail(&selection))
        } else {
            source.detail(&selection)
        };
        if on {
            // A source counts on the receipt only when it adds something to it.
            if selected_bytes > 0 || selected_files > 0 {
                on_count += 1;
            }
            total += selected_bytes;
            total_files += selected_files;
        }
        available_all += available;
        match categories.iter_mut().find(|c| c.0 == source.category) {
            Some(entry) => {
                entry.1 += if on { selected_bytes } else { 0 };
                entry.2 += available;
                entry.3 += 1;
            }
            None => categories.push((
                source.category,
                if on { selected_bytes } else { 0 },
                available,
                1,
            )),
        }
        sources.push(SourceView {
            id: source.id.as_str().to_owned(),
            label: source.label.clone(),
            category: source.category.as_str().to_owned(),
            on,
            detail,
            size: if unscanned > 0 && unscanned == supported {
                Size::unknown()
            } else {
                measured(if on { selected_bytes } else { available })
            },
            risk: if on {
                row_risk.map(RiskView::from)
            } else {
                None
            },
            options,
            drill,
        });
    }

    let left_out = available_all.saturating_sub(total);
    let state = if let Some(flush) = input.flush {
        if !flush.finished {
            ViewState::Flushing
        } else if flush.problems().is_empty() {
            ViewState::Done
        } else {
            ViewState::Error
        }
    } else if input.scanning.is_some() {
        ViewState::Scanning
    } else if input.report.is_none() {
        ViewState::Idle
    } else if total == 0 {
        ViewState::Empty
    } else {
        ViewState::Ready
    };
    let sentence = sentence(state, on_count, total_files, left_out, units);

    let mut notices = Vec::new();
    if let Some(version) = input.update {
        notices.push(Notice {
            kind: NoticeKind::Update,
            tag: "UPDATE".to_owned(),
            message: format!("flushr {version} is available."),
            action: Some("Install and restart".to_owned()),
        });
    }
    if admin_found && !input.elevated {
        notices.push(Notice {
            kind: NoticeKind::Admin,
            tag: "NEEDS ADMIN".to_owned(),
            message: "Some System items can only be cleaned with administrator rights.".to_owned(),
            action: Some("Restart as administrator".to_owned()),
        });
    }
    for source in &sources {
        if let Some(reason) = input
            .running
            .iter()
            .find(|(id, _)| id.as_str() == source.id)
            .map(|(_, r)| r)
        {
            notices.push(Notice {
                kind: NoticeKind::Running,
                tag: "SKIPPED".to_owned(),
                message: format!("{} is left alone: {reason}.", source.label),
                action: None,
            });
        }
    }
    if let Some(report) = input.report {
        notices.extend(unavailable(input.catalog, report));
    }

    let status = if let Some(error) = input.error {
        Status {
            kind: StatusKind::Error,
            message: error.to_owned(),
        }
    } else if let Some(flush) = input.flush
        && !flush.finished
    {
        Status {
            kind: StatusKind::Busy,
            message: format!(
                "{} · {} of {} files",
                if flush.dry_run {
                    "Rehearsing"
                } else {
                    "Flushing"
                },
                group(flush.deleted()),
                group(flush.planned_items)
            ),
        }
    } else if let Some(progress) = input.scanning {
        Status {
            kind: StatusKind::Busy,
            message: scan_status(progress),
        }
    } else if let Some(flush) = input.flush {
        flush_status(flush, units, input.scanned_ms)
    } else if input.report.is_none() {
        Status {
            kind: StatusKind::Ready,
            message: "Ready · not scanned".to_owned(),
        }
    } else {
        let mut message = format!(
            "Ready · {} files · {} sources",
            group(all_files),
            sources.len()
        );
        if let Some(ms) = input.scanned_ms {
            message.push_str(" · ");
            message.push_str(&seconds(ms));
        }
        Status {
            kind: StatusKind::Ready,
            message,
        }
    };

    CleanView {
        state,
        units: match units {
            Units::Iec => "iec",
            Units::Si => "si",
        }
        .to_owned(),
        theme: match input.settings.general.theme {
            Theme::System => "system",
            Theme::Paper => "paper",
            Theme::Ink => "ink",
        }
        .to_owned(),
        confirm: match input.settings.cleaning.confirm {
            Confirm::Hold => "hold",
            Confirm::Type => "type",
        }
        .to_owned(),
        total: Size::new(total, units),
        total_files: to_f64(total_files),
        source_count: on_count,
        left_out: Size::new(left_out, units),
        sentence,
        categories: categories
            .into_iter()
            .map(|(category, selected, available, count)| CategoryView {
                category: category.as_str().to_owned(),
                label: category_label(category).to_owned(),
                selected: measured(selected),
                available: measured(available),
                source_count: count,
            })
            .collect(),
        sources,
        notices,
        status,
        scanned_ms: input.scanned_ms.map(to_f64),
        scanned_at: input.scanned_at.map(to_f64),
        progress: input
            .scanning
            .map(|p| Progress::new(p, input.catalog, units)),
        flush: input.flush.map(|flush| flush_view(flush, units)),
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn line_view(line: &Line, units: Units) -> FlushLine {
    let (state, reason, bytes) = match &line.state {
        LineState::Pending => ("pending", None, line.planned),
        LineState::Running => ("running", None, line.planned),
        LineState::Done => ("done", None, line.freed),
        LineState::Skipped(reason) => ("skipped", Some(reason.clone()), line.planned),
        LineState::Failed(reason) => ("failed", Some(reason.clone()), line.planned),
    };
    FlushLine {
        id: format!("{}/{}", line.cleaner, line.option),
        label: line.label.clone(),
        size: Size::new(bytes, units),
        state: state.to_owned(),
        reason,
    }
}

fn flush_status(flush: &FlushRecord, units: Units, scanned_ms: Option<u64>) -> Status {
    let elapsed = seconds(flush.elapsed_ms);
    let problems = flush.problems();
    let freed = ByteSize(flush.freed()).display(units);
    let (kind, message) = if problems.is_empty() {
        let message = if flush.dry_run {
            format!("Rehearsed · {freed} would be freed · {elapsed}")
        } else if flush.cancelled {
            format!("Cancelled · {freed} freed · {elapsed}")
        } else if let Some(left) = flush.left {
            let mut message = format!("Rescanned · {} left", ByteSize(left).display(units));
            if let Some(ms) = scanned_ms {
                message.push_str(" · ");
                message.push_str(&seconds(ms));
            }
            message
        } else {
            format!("Flushed · {freed} freed · {elapsed}")
        };
        (StatusKind::Ready, message)
    } else {
        let names: Vec<&str> = problems
            .iter()
            .take(2)
            .map(|line| line.label.as_str())
            .collect();
        (
            StatusKind::Error,
            format!(
                "Finished with {} · {} · {elapsed}",
                plural(problems.len(), "error", "errors"),
                names.join(", ")
            ),
        )
    };
    Status { kind, message }
}

#[allow(
    clippy::too_many_lines,
    reason = "one match per state keeps the texts together"
)]
fn flush_view(flush: &FlushRecord, units: Units) -> FlushView {
    let freed = Size::new(flush.freed(), units);
    let planned = Size::new(flush.planned_bytes, units);
    let files = group(flush.deleted());
    let elapsed = seconds(flush.elapsed_ms);
    let problems = flush.problems();
    let (eyebrow, unit, sentence) = if !flush.finished {
        let unit = if freed.unit == planned.unit {
            format!("{} of {}", freed.unit, planned.value)
        } else {
            format!("{} of {}", freed.unit, planned.text)
        };
        let sentence = match (&flush.current, flush.dry_run) {
            (Some(current), false) => format!(
                "Deleting {current} — {files} of {} files. Whatever is gone shows up on the receipt.",
                group(flush.planned_items)
            ),
            (Some(current), true) => format!(
                "Checking {current} — {files} of {} files. Nothing is deleted.",
                group(flush.planned_items)
            ),
            (None, _) => "Planning what to remove…".to_owned(),
        };
        (
            if flush.dry_run {
                "Dry run…"
            } else {
                "Flushing…"
            }
            .to_owned(),
            unit,
            sentence,
        )
    } else if flush.dry_run {
        (
            "Dry run complete".to_owned(),
            format!("{} would be freed", freed.unit),
            format!("{files} files would be removed in {elapsed}. Nothing was deleted."),
        )
    } else if flush.cancelled {
        (
            "Flush cancelled".to_owned(),
            format!("{} freed", freed.unit),
            format!(
                "Stopped after {files} files in {elapsed}. What was already removed stays removed."
            ),
        )
    } else if let Some(first) = problems.first() {
        let stuck = Size::new(problems.iter().map(|line| line.planned).sum(), units);
        let reason = match &first.state {
            LineState::Skipped(reason) | LineState::Failed(reason) => reason.as_str(),
            _ => "",
        };
        let what = if problems.len() == 1 {
            format!("{} — {reason}", first.label)
        } else {
            format!("{} options, starting with {}", problems.len(), first.label)
        };
        (
            format!("Flushed with {}", plural(problems.len(), "error", "errors")),
            format!("{} freed", freed.unit),
            format!(
                "{} couldn’t be removed: {what}. Close the app and retry, or leave it for next time.",
                stuck.text
            ),
        )
    } else {
        let tail = match flush.left {
            Some(0) => " Nothing is left.".to_owned(),
            Some(left) => format!(
                " {} is left, all of it in sources you kept off the receipt.",
                ByteSize(left).display(units)
            ),
            None => String::new(),
        };
        (
            "Flushed".to_owned(),
            format!("{} freed", freed.unit),
            format!("{files} files removed in {elapsed}.{tail}"),
        )
    };
    let mut cleaners: Vec<&str> = flush.lines.iter().map(|l| l.cleaner.as_str()).collect();
    cleaners.dedup();
    let mut done: Vec<&str> = flush
        .lines
        .iter()
        .filter(|line| line.state == LineState::Done)
        .map(|line| line.cleaner.as_str())
        .collect();
    done.dedup();
    FlushView {
        eyebrow,
        freed,
        unit,
        sentence,
        lines: flush
            .lines
            .iter()
            .map(|line| line_view(line, units))
            .collect(),
        sources: u32::try_from(cleaners.len()).unwrap_or(u32::MAX),
        sources_done: u32::try_from(done.len()).unwrap_or(u32::MAX),
        files: to_f64(flush.deleted()),
        percent: flush.percent(),
        elapsed,
        dry_run: flush.dry_run,
        cancelled: flush.cancelled,
        errors: u32::try_from(problems.len()).unwrap_or(u32::MAX),
        finished_at: flush.finished_at.map(to_f64),
        retry: flush.retry_label(),
    }
}

impl Progress {
    /// Formats scan counts in `units`, naming the current option from `catalog`.
    #[must_use]
    pub fn new(counts: &ScanCounts, catalog: &Catalog, units: Units) -> Self {
        let current = counts.current.as_ref().map(|(cleaner, option)| {
            let source = catalog.sources.iter().find(|s| s.id == *cleaner);
            let source_label =
                source.map_or_else(|| cleaner.as_str().to_owned(), |s| s.label.clone());
            let option_label = source
                .and_then(|s| s.option(option.as_str()))
                .map_or_else(|| option.as_str().to_owned(), |o| o.label.clone());
            (cleaner.as_str().to_owned(), source_label, option_label)
        });
        let sentence = match &current {
            Some((_, source, option)) => format!(
                "Reading {source} · {option} — {} so far.",
                files_phrase(counts.files)
            ),
            None => match &counts.indexing {
                Some(volume) => format!("Indexing {volume} so folders read faster…"),
                None => "Measuring what can go…".to_owned(),
            },
        };
        let (source, source_label, option) = match current {
            Some((id, source, option)) => (Some(id), Some(source), Some(option)),
            None => (None, None, None),
        };
        Self {
            done: counts.done,
            total: counts.total,
            files: to_f64(counts.files),
            bytes: Size::new(counts.bytes, units),
            source,
            source_label,
            option,
            sentence,
            status: scan_status(counts),
            indexing: counts.indexing.clone(),
        }
    }
}

/// `1 file` or `3,208 files`.
fn files_phrase(files: u64) -> String {
    if files == 1 {
        "1 file".to_owned()
    } else {
        format!("{} files", group(files))
    }
}

/// The status bar while a scan runs.
fn scan_status(counts: &ScanCounts) -> String {
    let indexing = counts
        .indexing
        .as_ref()
        .map(|volume| format!(" · indexing {volume}"))
        .unwrap_or_default();
    format!(
        "Scanning{indexing} · {} of {} options · {} files",
        counts.done,
        counts.total,
        group(counts.files)
    )
}

fn sentence(state: ViewState, sources: u32, files: u64, left_out: u64, units: Units) -> String {
    match state {
        ViewState::Idle => "Nothing measured yet. Scan to see what can go.".to_owned(),
        ViewState::Scanning => "Measuring what can go…".to_owned(),
        ViewState::Flushing | ViewState::Done | ViewState::Error => String::new(),
        ViewState::Empty => "Nothing to flush. Switch a source on to add it.".to_owned(),
        ViewState::Ready => {
            let noun = if sources == 1 { "source" } else { "sources" };
            let mut text = format!("{sources} {noun}, {} files.", group(files));
            if left_out > 0 {
                text = format!(
                    "{text} {} more stays out until you add it.",
                    ByteSize(left_out).display(units)
                );
            }
            text
        }
    }
}

/// Display label of a category.
#[must_use]
pub fn category_label(category: Category) -> &'static str {
    match category {
        Category::System => "System",
        Category::Browsers => "Browsers",
        Category::Apps => "Apps",
        Category::Dev => "Developer tools",
        Category::Media => "Media",
        Category::Other => "Other",
    }
}

/// `1234567` → `1,234,567`.
#[must_use]
pub fn group(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn seconds(ms: u64) -> String {
    format!("{}.{} s", ms / 1000, (ms % 1000) / 100)
}

#[allow(clippy::cast_precision_loss, reason = "IPC numbers; exact below 2^53")]
fn to_f64(n: u64) -> f64 {
    n as f64
}

/// Severity order used for row tags: danger first.
#[must_use]
pub fn more_severe(a: RiskLevel, b: RiskLevel) -> bool {
    a > b
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use std::collections::BTreeSet;

    use flushr_core::catalog::{RiskTag, SourceOption};
    use flushr_core::rules::OptionId;
    use flushr_scan::OptionScan;

    use super::*;
    use crate::flush::Step;

    const MIB: u64 = 1024 * 1024;

    fn no_choice() -> Choice<'static> {
        static NONE: std::sync::LazyLock<HashMap<std::path::PathBuf, bool>> =
            std::sync::LazyLock::new(HashMap::new);
        Choice {
            idle_days: 30,
            now: 0,
            overrides: &NONE,
        }
    }

    fn option(id: &str, risk: Option<Risk>, default_on: bool) -> SourceOption {
        SourceOption {
            id: OptionId::new(id),
            label: id.to_owned(),
            warning: None,
            risk,
            admin: false,
            supported: true,
            default_on,
        }
    }

    fn source(id: &str, category: Category, options: Vec<SourceOption>) -> Source {
        Source {
            id: CleanerId::new(id),
            label: id.to_owned(),
            category,
            community: false,
            options,
        }
    }

    fn catalog() -> Catalog {
        let signs_out = Risk {
            tag: RiskTag::SignsOut,
            level: RiskLevel::Caution,
        };
        let irreversible = Risk {
            tag: RiskTag::Irreversible,
            level: RiskLevel::Danger,
        };
        Catalog {
            sources: vec![
                source("system", Category::System, vec![option("tmp", None, true)]),
                source(
                    "google_chrome",
                    Category::Browsers,
                    vec![
                        option("cache", None, true),
                        option("cookies", Some(signs_out), false),
                        option("passwords", Some(irreversible), false),
                    ],
                ),
                source(
                    "firefox",
                    Category::Browsers,
                    vec![option("cache", None, true)],
                ),
                source(
                    "opera",
                    Category::Browsers,
                    vec![option("cache", None, true)],
                ),
            ],
        }
    }

    fn scan(cleaner: &str, option: &str, bytes: u64, files: u64) -> OptionScan {
        OptionScan {
            cleaner: CleanerId::new(cleaner),
            option: OptionId::new(option),
            status: OptionStatus::Complete,
            artifacts: Vec::new(),
            items: (0..files)
                .map(|i| flushr_scan::Item {
                    target: flushr_scan::Target::Path {
                        path: format!(r"C:\x\{i}").into(),
                    },
                    kind: flushr_scan::ItemKind::File,
                    bytes: 1,
                    operation: flushr_scan::Operation::Delete,
                })
                .collect(),
            files,
            bytes: ByteSize(bytes),
        }
    }

    fn report() -> ScanReport {
        ScanReport {
            options: vec![
                scan("system", "tmp", 0, 0),
                scan("google_chrome", "cache", 300 * MIB, 3),
                scan("google_chrome", "cookies", 2 * MIB, 1),
                scan("google_chrome", "passwords", MIB, 1),
                scan("firefox", "cache", 600 * MIB, 2),
                scan("opera", "cache", 0, 0),
            ],
            issues: Vec::new(),
            cancelled: false,
            shared: Vec::new(),
        }
    }

    fn view(
        selections: &Selections,
        settings: &Settings,
        report: Option<&ScanReport>,
    ) -> CleanView {
        let catalog = catalog();
        let running = BTreeMap::new();
        build(&ViewInput {
            catalog: &catalog,
            selections,
            settings,
            report,
            installed: None,
            scanning: None,
            scanned_ms: Some(812),
            scanned_at: Some(1),
            elevated: false,
            running: &running,
            flush: None,
            error: None,
            update: None,
            choice: no_choice(),
        })
    }

    #[test]
    fn rows_follow_selection_and_hide_absent_sources() {
        let report = report();
        let v = view(&Selections::new(), &Settings::default(), Some(&report));
        let ids: Vec<&str> = v.sources.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["system", "google_chrome", "firefox"]);
        let chrome = &v.sources[1];
        assert!(chrome.on);
        assert_eq!(chrome.size.text, "300 MiB");
        assert_eq!(chrome.detail, "1 of 3 on");
        assert_eq!(chrome.risk, None);
        assert_eq!(chrome.options[1].risk.as_ref().unwrap().tag, "SIGNS OUT");
        let browsers = &v.categories[1];
        assert_eq!(browsers.selected.text, "900 MiB");
        assert_eq!(browsers.available.text, "903 MiB");
        assert_eq!(v.state, ViewState::Ready);
        assert_eq!(v.total.value, "900");
        assert_eq!(v.total.unit, "MiB");
        assert_eq!(v.left_out.text, "3.00 MiB");
        assert_eq!(
            v.sentence,
            "2 sources, 5 files. 3.00 MiB more stays out until you add it."
        );
        assert_eq!(v.status.message, "Ready · 7 files · 3 sources · 0.8 s");
        assert_eq!(v.sources[2].detail, "2 items");
    }

    #[test]
    fn row_tag_is_the_most_severe_selected_option() {
        let report = report();
        let mut selections = Selections::new();
        selections.insert(
            CleanerId::new("google_chrome"),
            SourceSelection {
                selected: ["cookies", "passwords"]
                    .into_iter()
                    .map(OptionId::new)
                    .collect(),
                remembered: None,
            },
        );
        let v = view(&selections, &Settings::default(), Some(&report));
        let chrome = &v.sources[1];
        assert_eq!(chrome.risk.as_ref().unwrap().tag, "IRREVERSIBLE");
        assert_eq!(chrome.size.text, "3.00 MiB");
    }

    #[test]
    fn shared_links_count_on_the_first_holder_when_every_holder_is_on() {
        let holder = |cleaner: &str, artifact: Option<&str>| Holder {
            cleaner: CleanerId::new(cleaner),
            option: OptionId::new("cache"),
            artifact: artifact.map(Into::into),
        };
        let mut report = report();
        report.shared = vec![
            flushr_scan::SharedLinks {
                holders: vec![holder("firefox", None), holder("google_chrome", None)],
                files: 5,
                bytes: ByteSize(50 * MIB),
            },
            // An artifact the scan did not list is never chosen.
            flushr_scan::SharedLinks {
                holders: vec![
                    holder("firefox", Some(r"C:\p\x")),
                    holder("google_chrome", None),
                ],
                files: 1,
                bytes: ByteSize(MIB),
            },
        ];
        let v = view(&Selections::new(), &Settings::default(), Some(&report));
        let (chrome, firefox) = (&v.sources[1], &v.sources[2]);
        assert_eq!(firefox.size.text, "650 MiB");
        assert_eq!(
            firefox.options[0].size.text, "600 MiB",
            "options keep their own size"
        );
        assert_eq!(chrome.size.text, "300 MiB");
        assert_eq!(v.categories[1].selected.text, "950 MiB");
        assert_eq!(v.total.text, "950 MiB");

        let mut selections = Selections::new();
        selections.insert(
            CleanerId::new("google_chrome"),
            SourceSelection {
                selected: BTreeSet::new(),
                remembered: None,
            },
        );
        let v = view(&selections, &Settings::default(), Some(&report));
        assert_eq!(v.sources[2].size.text, "600 MiB");
        assert_eq!(v.total.text, "600 MiB");
    }

    #[test]
    fn off_rows_show_what_was_found_in_secondary() {
        let report = report();
        let mut selections = Selections::new();
        selections.insert(
            CleanerId::new("firefox"),
            SourceSelection {
                selected: BTreeSet::new(),
                remembered: None,
            },
        );
        let v = view(&selections, &Settings::default(), Some(&report));
        let firefox = &v.sources[2];
        assert!(!firefox.on);
        assert_eq!(firefox.size.text, "600 MiB");
        assert_eq!(v.total.text, "300 MiB");
    }

    #[test]
    fn before_a_scan_only_installed_sources_are_listed_without_sizes() {
        let catalog = catalog();
        let running = BTreeMap::new();
        let installed: BTreeSet<CleanerId> = [CleanerId::new("google_chrome")].into();
        let v = build(&ViewInput {
            catalog: &catalog,
            selections: &Selections::new(),
            settings: &Settings::default(),
            report: None,
            installed: Some(&installed),
            scanning: None,
            scanned_ms: None,
            scanned_at: None,
            elevated: false,
            running: &running,
            flush: None,
            error: None,
            update: None,
            choice: no_choice(),
        });
        assert_eq!(v.state, ViewState::Idle);
        let ids: Vec<&str> = v.sources.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["system", "google_chrome"]);
        assert!(v.sources.iter().all(|s| s.size.text == "—"));
        assert!(v.categories.iter().all(|c| c.available.text == "—"));
    }

    #[test]
    fn states_and_units() {
        let v = view(&Selections::new(), &Settings::default(), None);
        assert_eq!(v.state, ViewState::Idle);
        // The presence check has not answered yet: nothing is listed.
        assert_eq!(v.sources.len(), 0);
        assert_eq!(v.status.message, "Ready · not scanned");
        assert_eq!(v.sentence, "Nothing measured yet. Scan to see what can go.");

        let empty = ScanReport {
            options: vec![scan("system", "tmp", 0, 0)],
            issues: Vec::new(),
            cancelled: false,
            shared: Vec::new(),
        };
        let v = view(&Selections::new(), &Settings::default(), Some(&empty));
        assert_eq!(v.state, ViewState::Empty);
        assert_eq!(v.total.text, "0 B");

        let mut settings = Settings::default();
        settings.general.units = Units::Si;
        let si = ScanReport {
            options: vec![scan("system", "tmp", 1_500_000, 1)],
            issues: Vec::new(),
            cancelled: false,
            shared: Vec::new(),
        };
        let v = view(&Selections::new(), &settings, Some(&si));
        assert_eq!(v.total.text, "1.50 MB");
        assert_eq!(v.units, "si");
    }

    #[test]
    fn showing_every_source_lists_absent_ones() {
        let report = report();
        let mut settings = Settings::default();
        settings.cleaning.only_installed = false;
        let v = view(&Selections::new(), &settings, Some(&report));
        assert!(v.sources.iter().any(|s| s.id == "opera"));
    }

    fn flush_line(cleaner: &str, bytes: u64, items: u64, state: LineState) -> Line {
        Line {
            cleaner: CleanerId::new(cleaner),
            option: OptionId::new("cache"),
            label: cleaner.to_owned(),
            planned: bytes,
            items,
            state,
            freed: 0,
            deleted: 0,
        }
    }

    fn flush_record(second: LineState) -> FlushRecord {
        let mut record = FlushRecord::new(false, flushr_scan::CancelToken::new());
        record.apply(
            100,
            Step::Planned {
                lines: vec![
                    flush_line("chrome", 300 * MIB, 3, LineState::Pending),
                    flush_line("firefox", 600 * MIB, 2, second),
                ],
            },
        );
        record
    }

    fn flush_state(record: &FlushRecord) -> CleanView {
        let catalog = catalog();
        let running = BTreeMap::new();
        build(&ViewInput {
            catalog: &catalog,
            selections: &Selections::new(),
            settings: &Settings::default(),
            report: Some(&report()),
            installed: None,
            scanning: None,
            scanned_ms: Some(812),
            scanned_at: Some(1),
            elevated: false,
            running: &running,
            flush: Some(record),
            error: None,
            update: None,
            choice: no_choice(),
        })
    }

    #[test]
    fn a_source_whose_native_commands_all_failed_gets_a_notice() {
        let issue = |cleaner: &str, option: &str, path: &str| flushr_scan::ScanIssue {
            cleaner: CleanerId::new(cleaner),
            option: Some(OptionId::new(option)),
            path: path.to_owned(),
            message: "Docker Desktop is not running".to_owned(),
        };
        let mut report = report();
        report.issues = vec![
            issue("opera", "cache", "flushr.docker.build_cache"),
            issue("opera", "cache", "flushr.docker.unused_images"),
            // One failed option of several is a scan problem, not a skipped source.
            issue("google_chrome", "cache", "flushr.recycle_bin"),
            // A failing path is not a native command.
            issue("firefox", "cache", "C:/x"),
        ];
        let v = view(&Selections::new(), &Settings::default(), Some(&report));
        let messages: Vec<&str> = v.notices.iter().map(|n| n.message.as_str()).collect();
        assert_eq!(
            messages,
            ["opera is left alone: Docker Desktop is not running."]
        );
        assert_eq!(v.notices[0].tag, "SKIPPED");
    }

    #[test]
    fn a_running_flush_shows_progress() {
        let mut record = flush_record(LineState::Pending);
        let v = flush_state(&record);
        assert_eq!(v.state, ViewState::Flushing);
        let flush = v.flush.unwrap();
        assert_eq!(flush.eyebrow, "Flushing…");
        assert_eq!(flush.unit, "B of 900 MiB");
        assert_eq!(flush.sentence, "Planning what to remove…");
        assert_eq!(v.status.message, "Flushing · 0 of 5 files");

        record.apply(
            1500,
            Step::Started {
                cleaner: CleanerId::new("chrome"),
                option: OptionId::new("cache"),
            },
        );
        record.apply(
            2000,
            Step::Finished {
                cleaner: CleanerId::new("chrome"),
                option: OptionId::new("cache"),
                freed: 300 * MIB,
                deleted: 3,
            },
        );
        let flush = flush_state(&record).flush.unwrap();
        assert_eq!(flush.unit, "MiB of 900");
        assert_eq!(flush.freed.value, "300");
        assert_eq!(flush.percent, 33);
        assert_eq!(flush.lines[0].state, "done");
        assert_eq!(flush.lines[1].state, "pending");
        assert_eq!(flush.lines[1].size.text, "600 MiB");
        assert_eq!(
            flush.sentence,
            "Deleting chrome — 3 of 5 files. Whatever is gone shows up on the receipt."
        );
    }

    #[test]
    fn a_clean_flush_is_done_and_says_what_is_left() {
        let mut record = flush_record(LineState::Pending);
        record.lines.truncate(1);
        record.apply(
            2000,
            Step::Finished {
                cleaner: CleanerId::new("chrome"),
                option: OptionId::new("cache"),
                freed: 300 * MIB,
                deleted: 3,
            },
        );
        record.finish(&flushr_clean::FlushReport::default(), 4600, 10);
        record.left = Some(0);
        let v = flush_state(&record);
        assert_eq!(v.state, ViewState::Done);
        let flush = v.flush.unwrap();
        assert_eq!(flush.eyebrow, "Flushed");
        assert_eq!(flush.unit, "MiB freed");
        assert_eq!(flush.sentence, "3 files removed in 4.6 s. Nothing is left.");
        assert_eq!(flush.errors, 0);
        assert_eq!(flush.retry, None);
        assert_eq!(v.status.message, "Rescanned · 0 B left · 0.8 s");
        assert_eq!(v.status.kind, StatusKind::Ready);
    }

    #[test]
    fn skipped_sources_make_the_error_state_with_a_retry() {
        let mut record = flush_record(LineState::Skipped("firefox.exe is running".to_owned()));
        record.apply(
            2000,
            Step::Finished {
                cleaner: CleanerId::new("chrome"),
                option: OptionId::new("cache"),
                freed: 300 * MIB,
                deleted: 3,
            },
        );
        record.finish(&flushr_clean::FlushReport::default(), 4600, 10);
        let v = flush_state(&record);
        assert_eq!(v.state, ViewState::Error);
        let flush = v.flush.unwrap();
        assert_eq!(flush.eyebrow, "Flushed with 1 error");
        assert_eq!(
            flush.sentence,
            "600 MiB couldn’t be removed: firefox — firefox.exe is running. Close the app and retry, or leave it for next time."
        );
        assert_eq!(flush.retry.as_deref(), Some("Retry firefox"));
        assert_eq!(flush.lines[1].state, "skipped");
        assert_eq!(
            flush.lines[1].reason.as_deref(),
            Some("firefox.exe is running")
        );
        assert_eq!((flush.sources, flush.sources_done), (2, 1));
        assert_eq!(v.status.kind, StatusKind::Error);
        assert_eq!(v.status.message, "Finished with 1 error · firefox · 4.6 s");
    }

    #[test]
    fn numbers_are_grouped() {
        assert_eq!(group(0), "0");
        assert_eq!(group(999), "999");
        assert_eq!(group(118_204), "118,204");
        assert_eq!(group(1_234_567), "1,234,567");
        assert_eq!(seconds(812), "0.8 s");
    }
}
