//! The Projects view: developer project artifacts, chosen one by one.
//!
//! The `projects` source finds build output and dependency folders inside the owner's
//! projects. Its options are the artifact kinds; on top of them each artifact is chosen on
//! its own. An artifact goes on the receipt when its kind is selected and, unless the owner
//! switched it by hand, its project has been idle for more than `cleaning.project_idle_days`.
//! Hand switches are kept in memory, by folder, until flushr closes; they are not saved.
//!
//! [`chosen`] gives the view the selected size of each kind, [`effective`] narrows a scan
//! report to the chosen artifacts for a flush, and [`build`] draws the Projects view.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};

use flushr_core::catalog::{Catalog, Risk, Source, SourceSelection};
use flushr_core::rules::OptionId;
use flushr_core::size::{ByteSize, Units};
use flushr_scan::{Artifact, OptionScan, ScanReport};
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::view::{RiskView, Size, group};

/// Cleaner id of the developer projects source.
pub const SOURCE: &str = "projects";

const DAY: u64 = 86_400;

/// How artifacts are chosen besides their kind.
#[derive(Debug, Clone, Copy)]
pub struct Choice<'a> {
    /// A project is idle when it has not changed for more than this many days.
    pub idle_days: u32,
    /// Now, in seconds since the Unix epoch.
    pub now: u64,
    /// Artifacts switched by hand, by folder.
    pub overrides: &'a HashMap<PathBuf, bool>,
}

impl Choice<'_> {
    /// Whether a project that last changed at `last_activity` is idle. A project whose
    /// activity is unknown is treated as active, so it stays out until the owner adds it.
    #[must_use]
    pub fn idle(&self, last_activity: Option<u64>) -> bool {
        last_activity
            .is_some_and(|at| self.now.saturating_sub(at) > u64::from(self.idle_days) * DAY)
    }

    /// Whether `artifact` is chosen, its kind aside.
    #[must_use]
    pub fn on(&self, artifact: &Artifact) -> bool {
        self.overrides
            .get(&artifact.path)
            .copied()
            .unwrap_or_else(|| artifact.idle(self.idle_days, self.now))
    }
}

/// Bytes and files of the chosen artifacts of each kind, by option id.
#[must_use]
pub fn chosen<'r>(
    report: &'r ScanReport,
    choice: &Choice<'_>,
    selected: &BTreeSet<OptionId>,
) -> HashMap<&'r str, (u64, u64)> {
    // A chosen artifact inside another chosen artifact of a selected kind (`target\debug    // incremental` inside `target`) goes with the outer one and is not added again.
    let outer: Vec<&Path> = projects_options(report)
        .filter(|option| selected.contains(&option.option))
        .flat_map(|option| &option.artifacts)
        .filter(|artifact| choice.on(artifact))
        .map(|artifact| artifact.path.as_path())
        .collect();
    let inside = |path: &Path| {
        outer
            .iter()
            .any(|folder| path != *folder && path.starts_with(folder))
    };
    projects_options(report)
        .map(|option| {
            let (bytes, files) = option
                .artifacts
                .iter()
                .filter(|artifact| choice.on(artifact) && !inside(&artifact.path))
                .fold((0, 0), |(bytes, files), artifact| {
                    (bytes + artifact.bytes.bytes(), files + artifact.files)
                });
            (option.option.as_str(), (bytes, files))
        })
        .collect()
}

/// `report` with the projects options narrowed to the chosen artifacts: the items inside
/// the others are dropped, so a flush cannot reach them.
#[must_use]
pub fn effective(report: &ScanReport, choice: &Choice<'_>) -> ScanReport {
    let mut narrowed = report.clone();
    narrowed.retain_artifacts(|artifact| choice.on(artifact));
    narrowed
}

fn projects_options(report: &ScanReport) -> impl Iterator<Item = &OptionScan> {
    report
        .options
        .iter()
        .filter(|option| option.cleaner.as_str() == SOURCE)
}

/// Projects with a chosen artifact of a selected kind, and all projects found.
#[must_use]
pub fn counts(report: &ScanReport, selection: &SourceSelection, choice: &Choice<'_>) -> (u32, u32) {
    let mut projects: HashMap<&Path, bool> = HashMap::new();
    for option in projects_options(report) {
        let kind_on = selection.selected.contains(&option.option);
        for artifact in &option.artifacts {
            *projects.entry(artifact.project.as_path()).or_default() |=
                kind_on && choice.on(artifact);
        }
    }
    let on = projects.values().filter(|on| **on).count();
    (
        u32::try_from(on).unwrap_or(u32::MAX),
        u32::try_from(projects.len()).unwrap_or(u32::MAX),
    )
}

/// Every artifact folder of the project at `project`.
#[must_use]
pub fn artifacts_of<'r>(report: &'r ScanReport, project: &Path) -> Vec<&'r Artifact> {
    projects_options(report)
        .flat_map(|option| &option.artifacts)
        .filter(|artifact| artifact.project == project)
        .collect()
}

/// Whether `path` is an artifact folder the last scan found.
#[must_use]
pub fn is_artifact(report: &ScanReport, path: &Path) -> bool {
    projects_options(report)
        .flat_map(|option| &option.artifacts)
        .any(|artifact| artifact.path == path)
}

/// One kind chip: an option of the projects source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct KindView {
    /// Option id.
    pub id: String,
    /// Short chip text, e.g. `node_modules`.
    pub label: String,
    /// Full option label.
    pub title: String,
    /// The kind is selected.
    pub on: bool,
    /// Everything of this kind the scan found.
    pub size: Size,
    /// Artifacts of this kind.
    pub count: u32,
    /// Consequence tag.
    pub risk: Option<RiskView>,
}

/// One artifact line inside an expanded project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactView {
    /// Full folder path: the key for switching it.
    pub path: String,
    /// Folder relative to the project, e.g. `android\app\build`.
    pub name: String,
    /// Option id of its kind.
    pub kind: String,
    /// On the receipt.
    pub on: bool,
    /// Its kind is selected; when not, switching the artifact changes nothing yet.
    pub kind_on: bool,
    /// Bytes freed by deleting it.
    pub size: Size,
    /// Consequence tag of its kind.
    pub risk: Option<RiskView>,
}

/// One project row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    /// Project folder: the key for switching it.
    pub path: String,
    /// Folder name.
    pub name: String,
    /// Where it sits in its group, its kinds and when it last changed.
    pub detail: String,
    /// Any of its artifacts is on the receipt.
    pub on: bool,
    /// It has been idle for more than the configured days.
    pub idle: bool,
    /// Selected size when on, everything found when off.
    pub size: Size,
    /// Most severe tag among its chosen artifacts.
    pub risk: Option<RiskView>,
    /// Artifact lines, largest first.
    pub artifacts: Vec<ArtifactView>,
}

/// Projects under one folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectGroup {
    /// Folder shown in the group header, e.g. `C:\Repositories`.
    pub label: String,
    /// Selected bytes.
    pub selected: Size,
    /// Everything found.
    pub available: Size,
    /// Project rows, largest first.
    pub projects: Vec<ProjectView>,
}

/// Everything the Projects view draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectsView {
    /// A scan has run.
    pub scanned: bool,
    /// Selected total.
    pub total: Size,
    /// Everything found.
    pub available: Size,
    /// Projects found.
    pub project_count: u32,
    /// Projects idle for more than `idle_days`.
    pub idle_count: u32,
    /// Projects with something on the receipt.
    pub on_count: u32,
    /// The idle threshold in days.
    pub idle_days: u32,
    /// Hero sentence.
    pub sentence: String,
    /// The folders the owner chose to look in; empty means every fixed drive.
    pub roots: Vec<String>,
    /// `All fixed drives`, or the chosen folders.
    pub roots_label: String,
    /// Kind chips in rule order.
    pub kinds: Vec<KindView>,
    /// Projects grouped by folder, largest group first.
    pub groups: Vec<ProjectGroup>,
}

/// What [`build`] reads.
#[derive(Debug, Clone, Copy)]
pub struct ProjectsInput<'a> {
    /// Source catalog.
    pub catalog: &'a Catalog,
    /// Selection of the projects source.
    pub selection: &'a SourceSelection,
    /// Last finished scan.
    pub report: Option<&'a ScanReport>,
    /// How artifacts are chosen.
    pub choice: Choice<'a>,
    /// Folders searched, to group the projects (the configured ones, or every fixed drive
    /// and the profile).
    pub search_roots: &'a [PathBuf],
    /// The folders the owner configured.
    pub configured: &'a [String],
    /// Size units.
    pub units: Units,
}

struct Project<'r> {
    path: &'r Path,
    last_activity: Option<u64>,
    artifacts: Vec<(&'r Artifact, &'r OptionId)>,
}

/// Builds the Projects view.
#[must_use]
pub fn build(input: &ProjectsInput<'_>) -> ProjectsView {
    let units = input.units;
    let source = input.catalog.source(SOURCE);

    let mut projects: BTreeMap<&Path, Project<'_>> = BTreeMap::new();
    let mut kind_totals: HashMap<&str, (u64, u32)> = HashMap::new();
    if let Some(report) = input.report {
        for option in projects_options(report) {
            for artifact in &option.artifacts {
                let entry = kind_totals.entry(option.option.as_str()).or_default();
                entry.0 += artifact.bytes.bytes();
                entry.1 += 1;
                let project = projects
                    .entry(artifact.project.as_path())
                    .or_insert_with(|| Project {
                        path: artifact.project.as_path(),
                        last_activity: None,
                        artifacts: Vec::new(),
                    });
                project.last_activity = project.last_activity.max(artifact.last_activity);
                project.artifacts.push((artifact, &option.option));
            }
        }
    }

    let kinds = kinds(source, input.selection, &kind_totals, units);

    let mut groups: BTreeMap<PathBuf, (u64, u64, Vec<ProjectView>)> = BTreeMap::new();
    let (mut total, mut available, mut idle_count, mut on_count) = (0u64, 0u64, 0u32, 0u32);
    for project in projects.values() {
        let group_path = group_of(project.path, input.search_roots);
        let (row, selected, found) = row(project, input, source, &group_path);
        total += selected;
        available += found;
        idle_count += u32::from(row.idle);
        on_count += u32::from(row.on);
        let entry = groups.entry(group_path).or_default();
        entry.0 += selected;
        entry.1 += found;
        entry.2.push(row);
    }

    let mut groups: Vec<(PathBuf, u64, ProjectGroup)> = groups
        .into_iter()
        .map(|(path, (selected, found, mut projects))| {
            projects.sort_by(|a, b| b.size_found().total_cmp(&a.size_found()));
            let label = path.display().to_string();
            (
                path,
                found,
                ProjectGroup {
                    label,
                    selected: Size::new(selected, units),
                    available: Size::new(found, units),
                    projects,
                },
            )
        })
        .collect();
    groups.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let project_count = u32::try_from(projects.len()).unwrap_or(u32::MAX);
    let sentence = sentence(
        input,
        project_count,
        idle_count,
        available.saturating_sub(total),
    );

    ProjectsView {
        scanned: input.report.is_some(),
        total: Size::new(total, units),
        available: Size::new(available, units),
        project_count,
        idle_count,
        on_count,
        idle_days: input.choice.idle_days,
        sentence,
        roots: input.configured.to_vec(),
        roots_label: if input.configured.is_empty() {
            "All fixed drives".to_owned()
        } else {
            input.configured.join(" · ")
        },
        kinds,
        groups: groups.into_iter().map(|(_, _, group)| group).collect(),
    }
}

impl ProjectView {
    fn size_found(&self) -> f64 {
        self.artifacts.iter().map(|a| a.size.bytes).sum()
    }
}

/// One project row, with its selected and found bytes.
fn row(
    project: &Project<'_>,
    input: &ProjectsInput<'_>,
    source: Option<&Source>,
    group_path: &Path,
) -> (ProjectView, u64, u64) {
    let units = input.units;
    let risk_of = |id: &OptionId| -> Option<Risk> {
        source
            .and_then(|s| s.option(id.as_str()))
            .and_then(|o| o.risk)
    };
    let idle = input.choice.idle(project.last_activity);
    let mut artifacts = project.artifacts.clone();
    artifacts.sort_by_key(|(artifact, _)| std::cmp::Reverse(artifact.bytes.bytes()));
    let (mut selected, mut found) = (0u64, 0u64);
    let mut risk: Option<Risk> = None;
    let lines: Vec<ArtifactView> = artifacts
        .iter()
        .map(|(artifact, kind)| {
            let kind_on = input.selection.selected.contains(*kind);
            let on = kind_on && input.choice.on(artifact);
            found += artifact.bytes.bytes();
            if on {
                selected += artifact.bytes.bytes();
                if let Some(r) = risk_of(kind)
                    && risk.is_none_or(|known| r.level > known.level)
                {
                    risk = Some(r);
                }
            }
            ArtifactView {
                path: artifact.path.display().to_string(),
                name: relative(&artifact.path, project.path),
                kind: kind.as_str().to_owned(),
                on,
                kind_on,
                size: Size::new(artifact.bytes.bytes(), units),
                risk: risk_of(kind).map(RiskView::from),
            }
        })
        .collect();
    let on = lines.iter().any(|line| line.on);
    let ecosystems: BTreeSet<&str> = artifacts
        .iter()
        .map(|(_, kind)| ecosystem(kind.as_str()))
        .collect();
    let mut detail: Vec<String> = Vec::new();
    if let Some(parent) = project.path.parent()
        && parent != group_path
        && parent.starts_with(group_path)
    {
        detail.push(relative(parent, group_path));
    }
    detail.push(ecosystems.into_iter().collect::<Vec<_>>().join(" · "));
    if let Some(activity) = activity(project.last_activity, input.choice.now, idle) {
        detail.push(activity);
    }
    let view = ProjectView {
        path: project.path.display().to_string(),
        name: folder_name(project.path),
        detail: detail.join(" · "),
        on,
        idle,
        size: Size::new(if on { selected } else { found }, units),
        risk: risk.map(RiskView::from),
        artifacts: lines,
    };
    (view, selected, found)
}

/// The kind chips: the supported options of the projects source.
fn kinds(
    source: Option<&Source>,
    selection: &SourceSelection,
    totals: &HashMap<&str, (u64, u32)>,
    units: Units,
) -> Vec<KindView> {
    let Some(source) = source else {
        return Vec::new();
    };
    source
        .options
        .iter()
        .filter(|option| option.supported)
        .map(|option| {
            let (bytes, count) = totals.get(option.id.as_str()).copied().unwrap_or_default();
            KindView {
                id: option.id.as_str().to_owned(),
                label: chip_label(option.id.as_str(), &option.label),
                title: option.label.clone(),
                on: selection.selected.contains(&option.id),
                size: Size::new(bytes, units),
                count,
                risk: option.risk.map(RiskView::from),
            }
        })
        .collect()
}

/// The hero sentence of the Projects view.
fn sentence(input: &ProjectsInput<'_>, projects: u32, idle: u32, left_out: u64) -> String {
    if input.report.is_none() {
        return "Nothing measured yet. Scan to find your projects.".to_owned();
    }
    if projects == 0 {
        return "No projects found. Add a folder to look in.".to_owned();
    }
    let verb = if projects == 1 {
        "project is"
    } else {
        "projects are"
    };
    let mut text = format!(
        "{idle} of {} {verb} idle for more than {} days.",
        group(u64::from(projects)),
        input.choice.idle_days
    );
    if left_out > 0 {
        text.push(' ');
        text.push_str(&ByteSize(left_out).display(input.units).to_string());
        text.push_str(" more stays out until you add it.");
    }
    text
}

/// The folder a project is listed under: the deepest search root holding it, or for a drive
/// root, the drive's top-level folder (`C:\Repositories` rather than `C:\`).
fn group_of(project: &Path, roots: &[PathBuf]) -> PathBuf {
    let root = roots
        .iter()
        .filter(|root| project.starts_with(root))
        .max_by_key(|root| root.components().count());
    match root {
        Some(root) if root.parent().is_none() => {
            let below = project
                .strip_prefix(root)
                .ok()
                .and_then(|rest| rest.components().next());
            match below {
                Some(Component::Normal(first)) if root.join(first) != project => root.join(first),
                _ => root.clone(),
            }
        }
        Some(root) => root.clone(),
        None => project.parent().unwrap_or(project).to_path_buf(),
    }
}

/// `path` relative to `base`, or its folder name when it is `base` itself.
fn relative(path: &Path, base: &Path) -> String {
    match path.strip_prefix(base) {
        Ok(rest) if !rest.as_os_str().is_empty() => rest.display().to_string(),
        _ => folder_name(path),
    }
}

/// The last component of `path`, or all of it for a drive root.
fn folder_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// When the project last changed, as the detail line says it.
fn activity(last_activity: Option<u64>, now: u64, idle: bool) -> Option<String> {
    let days = now.saturating_sub(last_activity?) / DAY;
    Some(if idle {
        format!("idle {days} days")
    } else {
        match days {
            0 => "changed today".to_owned(),
            1 => "changed yesterday".to_owned(),
            n => format!("changed {n} days ago"),
        }
    })
}

/// The ecosystem an artifact kind belongs to, for the project detail line.
fn ecosystem(kind: &str) -> &'static str {
    match kind {
        "node_modules" | "js_build_cache" => "JavaScript",
        "rust_target" | "rust_incremental" => "Rust",
        "maven_target" | "gradle_build" => "Java",
        "dotnet_build" => ".NET",
        "flutter_build" => "Flutter",
        "python_venv" | "python_cache" => "Python",
        _ => "Other",
    }
}

/// The short text of a kind chip.
fn chip_label(kind: &str, label: &str) -> String {
    match kind {
        "node_modules" => "node_modules",
        "js_build_cache" => "JS caches",
        "rust_target" => "Rust target",
        "rust_incremental" => "Rust incremental",
        "maven_target" => "Maven target",
        "gradle_build" => "Gradle build",
        "dotnet_build" => "bin · obj",
        "flutter_build" => "Flutter build",
        "python_venv" => ".venv",
        "python_cache" => "__pycache__",
        _ => label,
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use flushr_core::catalog::{Category, RiskLevel, RiskTag, Source, SourceOption};
    use flushr_core::rules::CleanerId;
    use flushr_scan::{Item, ItemKind, Operation, OptionStatus, Target};

    use super::*;

    const NOW: u64 = 1_000 * DAY;
    const MIB: u64 = 1024 * 1024;

    fn artifact(path: &str, project: &str, mib: u64, days_ago: u64) -> Artifact {
        Artifact {
            path: path.into(),
            project: project.into(),
            files: 2,
            bytes: ByteSize(mib * MIB),
            last_activity: Some(NOW - days_ago * DAY),
        }
    }

    fn option(kind: &str, artifacts: Vec<Artifact>) -> OptionScan {
        let items = artifacts
            .iter()
            .flat_map(|a| {
                [
                    Item {
                        target: Target::Path {
                            path: a.path.join("a.js"),
                        },
                        kind: ItemKind::File,
                        bytes: a.bytes.bytes() / 2,
                        operation: Operation::Delete,
                    },
                    Item {
                        target: Target::Path {
                            path: a.path.join("deep").join("b.js"),
                        },
                        kind: ItemKind::File,
                        bytes: a.bytes.bytes() / 2,
                        operation: Operation::Delete,
                    },
                    Item {
                        target: Target::Path {
                            path: a.path.clone(),
                        },
                        kind: ItemKind::Dir,
                        bytes: 0,
                        operation: Operation::Delete,
                    },
                ]
            })
            .collect();
        OptionScan {
            cleaner: CleanerId::new(SOURCE),
            option: OptionId::new(kind),
            status: OptionStatus::Complete,
            files: artifacts.iter().map(|a| a.files).sum(),
            bytes: ByteSize(artifacts.iter().map(|a| a.bytes.bytes()).sum()),
            items,
            artifacts,
        }
    }

    fn report() -> ScanReport {
        ScanReport {
            options: vec![
                option(
                    "node_modules",
                    vec![
                        artifact(
                            r"C:\Repositories\nutria\node_modules",
                            r"C:\Repositories\nutria",
                            300,
                            90,
                        ),
                        artifact(
                            r"C:\Repositories\flushr\ui\node_modules",
                            r"C:\Repositories\flushr",
                            200,
                            0,
                        ),
                    ],
                ),
                option(
                    "python_venv",
                    vec![artifact(
                        r"C:\Repositories\nutria\api\.venv",
                        r"C:\Repositories\nutria",
                        100,
                        90,
                    )],
                ),
            ],
            issues: Vec::new(),
            cancelled: false,
            shared: Vec::new(),
        }
    }

    fn catalog() -> Catalog {
        let opt = |id: &str, default_on: bool| SourceOption {
            id: OptionId::new(id),
            label: id.to_owned(),
            warning: None,
            risk: Some(Risk {
                tag: RiskTag::LosesDownloads,
                level: RiskLevel::Caution,
            }),
            admin: false,
            supported: true,
            default_on,
        };
        Catalog {
            sources: vec![Source {
                id: CleanerId::new(SOURCE),
                label: "Projects".to_owned(),
                category: Category::Dev,
                community: false,
                options: vec![opt("node_modules", true), opt("python_venv", false)],
            }],
        }
    }

    #[test]
    fn idle_projects_are_chosen_and_overrides_win() {
        let report = report();
        let mut overrides = HashMap::new();
        let choice = Choice {
            idle_days: 30,
            now: NOW,
            overrides: &overrides,
        };
        let sizes = chosen(&report, &choice, &BTreeSet::new());
        assert_eq!(sizes["node_modules"], (300 * MIB, 2));
        assert_eq!(sizes["python_venv"], (100 * MIB, 2));

        overrides.insert(
            PathBuf::from(r"C:\Repositories\flushr\ui\node_modules"),
            true,
        );
        overrides.insert(PathBuf::from(r"C:\Repositories\nutria\node_modules"), false);
        let choice = Choice {
            idle_days: 30,
            now: NOW,
            overrides: &overrides,
        };
        assert_eq!(
            chosen(&report, &choice, &BTreeSet::new())["node_modules"],
            (200 * MIB, 2)
        );
    }

    #[test]
    fn an_artifact_inside_a_chosen_one_is_counted_once() {
        let report = ScanReport {
            options: vec![
                option(
                    "rust_target",
                    vec![artifact(r"C:\r\target", r"C:\r", 110, 90)],
                ),
                option(
                    "rust_incremental",
                    vec![artifact(r"C:\r\target\debug\incremental", r"C:\r", 45, 90)],
                ),
            ],
            issues: Vec::new(),
            cancelled: false,
            shared: Vec::new(),
        };
        let overrides = HashMap::new();
        let choice = Choice {
            idle_days: 30,
            now: NOW,
            overrides: &overrides,
        };
        let both: BTreeSet<OptionId> = [
            OptionId::new("rust_target"),
            OptionId::new("rust_incremental"),
        ]
        .into_iter()
        .collect();
        let sizes = chosen(&report, &choice, &both);
        assert_eq!(sizes["rust_target"].0, 110 * MIB);
        assert_eq!(sizes["rust_incremental"].0, 0);
        // With `target` off, the incremental cache counts on its own.
        let incremental: BTreeSet<OptionId> =
            [OptionId::new("rust_incremental")].into_iter().collect();
        assert_eq!(
            chosen(&report, &choice, &incremental)["rust_incremental"].0,
            45 * MIB
        );
    }

    #[test]
    fn unknown_activity_counts_as_active() {
        let overrides = HashMap::new();
        let choice = Choice {
            idle_days: 30,
            now: NOW,
            overrides: &overrides,
        };
        assert!(!choice.idle(None));
        assert!(!choice.idle(Some(NOW - 30 * DAY)));
        assert!(choice.idle(Some(NOW - 31 * DAY)));
    }

    #[test]
    fn the_effective_report_keeps_only_chosen_artifacts() {
        let report = report();
        let overrides = HashMap::new();
        let choice = Choice {
            idle_days: 30,
            now: NOW,
            overrides: &overrides,
        };
        let narrowed = effective(&report, &choice);
        let node = &narrowed.options[0];
        assert_eq!(node.artifacts.len(), 1);
        assert_eq!(node.items.len(), 3);
        assert!(node.items.iter().all(|item| match &item.target {
            Target::Path { path } => path.starts_with(r"C:\Repositories\nutria"),
            _ => false,
        }));
        assert_eq!(node.bytes.bytes(), 300 * MIB);
        assert_eq!(node.files, 2);
    }

    #[test]
    fn the_view_groups_projects_and_follows_kinds() {
        let report = report();
        let catalog = catalog();
        let overrides = HashMap::new();
        let selection = SourceSelection {
            selected: [OptionId::new("node_modules")].into(),
            remembered: None,
        };
        let roots = [PathBuf::from(r"C:\"), PathBuf::from(r"C:\Users\ana")];
        let view = build(&ProjectsInput {
            catalog: &catalog,
            selection: &selection,
            report: Some(&report),
            choice: Choice {
                idle_days: 30,
                now: NOW,
                overrides: &overrides,
            },
            search_roots: &roots,
            configured: &[],
            units: Units::Iec,
        });
        assert_eq!(view.project_count, 2);
        assert_eq!(view.idle_count, 1);
        assert_eq!(view.on_count, 1);
        assert_eq!(view.total.text, "300 MiB");
        assert_eq!(view.available.text, "600 MiB");
        assert_eq!(view.roots_label, "All fixed drives");
        assert_eq!(
            view.sentence,
            "1 of 2 projects are idle for more than 30 days. 300 MiB more stays out until you add it."
        );
        assert_eq!(view.kinds[0].label, "node_modules");
        assert_eq!(view.kinds[0].count, 2);
        assert!(!view.kinds[1].on);
        assert_eq!(view.groups.len(), 1);
        let group = &view.groups[0];
        assert_eq!(group.label, r"C:\Repositories");
        let nutria = &group.projects[0];
        assert_eq!(nutria.name, "nutria");
        assert!(nutria.on && nutria.idle);
        assert_eq!(nutria.detail, "JavaScript · Python · idle 90 days");
        assert_eq!(nutria.size.text, "300 MiB");
        assert_eq!(nutria.artifacts[1].name, r"api\.venv");
        assert!(!nutria.artifacts[1].on && !nutria.artifacts[1].kind_on);
        let flushr = &group.projects[1];
        assert!(!flushr.on);
        assert_eq!(flushr.detail, "JavaScript · changed today");
        assert_eq!(flushr.artifacts[0].name, r"ui\node_modules");
    }

    #[test]
    fn projects_group_under_their_search_root() {
        let roots = [PathBuf::from(r"C:\"), PathBuf::from(r"C:\Users\ana")];
        assert_eq!(
            group_of(Path::new(r"C:\Users\ana\code\app"), &roots),
            PathBuf::from(r"C:\Users\ana")
        );
        assert_eq!(
            group_of(Path::new(r"C:\work\a\b"), &roots),
            PathBuf::from(r"C:\work")
        );
        assert_eq!(
            group_of(Path::new(r"C:\app"), &roots),
            PathBuf::from(r"C:\")
        );
        assert_eq!(
            group_of(Path::new(r"D:\x\y"), &roots),
            PathBuf::from(r"D:\x")
        );
    }
}
