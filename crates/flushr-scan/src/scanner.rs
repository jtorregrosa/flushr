//! The scanner: resolves selected options to items, in parallel across options.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use flushr_core::rules::{
    Action, ActionKind, Cleaner, CleanerId, CleanerOption, Detection, NativeCommand, OptionId,
    RuleSet, Search, VarValue,
};
use flushr_core::size::ByteSize;
use rayon::prelude::*;

use crate::env::Environment;
use crate::expand::{VarValues, expand, expand_text, normalize};
use crate::filter::{Excluded, excluded, keep};
use crate::index::{Indexes, NtfsVolumes, letters_of};
use crate::model::{
    Artifact, CancelToken, Edit, Holder, Item, ItemKind, Operation, OptionScan, OptionStatus,
    ScanEvent, ScanIssue, ScanReport, ScanRequest, SharedLinks, Target,
};
use crate::native::NativeProbe;
use crate::projects::{ProjectListing, ProjectSpec, discover};
use crate::registry::{RegKeyPath, Registry};
use crate::search::{
    DeepListing, Found, HardLinks, Searcher, SharedWalks, Walk, is_below, path_key,
};

/// Scans loaded rules against this machine (or an injected environment and registry).
#[derive(Debug)]
pub struct Scanner<'r> {
    rules: &'r RuleSet,
    env: Environment,
    registry: Box<dyn Registry>,
    native: Option<Box<dyn NativeProbe>>,
    volumes: Option<Box<dyn NtfsVolumes>>,
}

/// Cleaner variables resolved once per cleaner, plus the problems met doing so.
#[derive(Debug, Default)]
struct Resolved {
    vars: VarValues,
    issues: Vec<ScanIssue>,
}

impl<'r> Scanner<'r> {
    /// A scanner over `rules`, resolving paths with `env` and registry entries with `registry`.
    #[must_use]
    pub fn new(rules: &'r RuleSet, env: Environment, registry: Box<dyn Registry>) -> Self {
        Self {
            rules,
            env,
            registry,
            native: None,
            volumes: None,
        }
    }

    /// Lists folders on NTFS volumes from an index of each volume, read once per scan through
    /// `volumes`. Without it, or for volumes it cannot read, folders are walked.
    #[must_use]
    pub fn with_volumes(mut self, volumes: Box<dyn NtfsVolumes>) -> Self {
        self.volumes = Some(volumes);
        self
    }

    /// Measures native commands (`flushr.*`) with `probe`. Without a probe, native actions
    /// find nothing and report nothing.
    #[must_use]
    pub fn with_native(mut self, probe: Box<dyn NativeProbe>) -> Self {
        self.native = Some(probe);
        self
    }

    /// Adds the item of a native command when the probe finds something to clean.
    fn native_item(
        &self,
        command: NativeCommand,
        collector: &mut Collector,
        searcher: &mut Searcher<'_>,
    ) {
        let Some(probe) = &self.native else {
            return;
        };
        match probe.probe(command) {
            Ok(Some(bytes)) => {
                collector.push(Item {
                    target: Target::Native {
                        command: command.command().to_owned(),
                    },
                    kind: ItemKind::Native,
                    bytes,
                    operation: Operation::Modify {
                        command: command.command().to_owned(),
                    },
                });
            }
            Ok(None) => {}
            Err(error) => searcher
                .problems
                .push((command.command().to_owned(), error.to_string())),
        }
    }

    /// Scans the requested options. Never modifies anything.
    ///
    /// Progress is sent to `events` when given (send failures are ignored); the last event is
    /// always [`ScanEvent::Finished`]. When `cancel` is triggered the scan returns promptly with
    /// the options finished so far and `cancelled` set.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "the fork-join phases of one scan read best together"
    )]
    pub fn scan(
        &self,
        request: &ScanRequest,
        events: Option<&Sender<ScanEvent>>,
        cancel: &CancelToken,
    ) -> ScanReport {
        let selected = self.selected(request);
        let mut cleaners: Vec<&Cleaner> = selected.iter().map(|(cleaner, _)| *cleaner).collect();
        cleaners.dedup_by(|a, b| a.id == b.id);
        let resolved: HashMap<&str, Resolved> = cleaners
            .par_iter()
            .map(|cleaner| (cleaner.id.as_str(), self.resolve_vars(cleaner, cancel)))
            .collect();

        // Deep options share one walk of the deep roots, which runs alongside the other
        // options (fork-join, no waiting on locks). Folders inside the deep roots that those
        // options walk are claimed: the deep walk leaves them out and takes their listings
        // after the join. The deep options then filter the whole listing.
        let (deep, plain): (Vec<_>, Vec<_>) = selected
            .iter()
            .enumerate()
            .partition(|(_, (_, option))| has_deep(option));
        // Project options share one discovery over the project roots, once the indexes exist.
        let (projects, plain): (Vec<_>, Vec<_>) = plain
            .into_iter()
            .partition(|(_, (_, option))| has_project(option));
        let specs: Vec<ProjectSpec> = projects
            .iter()
            .flat_map(|(_, (_, option))| option.actions.iter().filter_map(ProjectSpec::of))
            .collect();
        let project_roots: &[PathBuf] = if specs.is_empty() {
            &[]
        } else {
            &request.projects.roots
        };
        let vars_of = |cleaner: &Cleaner| vars_in(&resolved, cleaner);
        // The folders walk actions will walk: to claim them and to know which volumes to index.
        let walk_roots: Vec<Vec<PathBuf>> = if deep.is_empty() && self.volumes.is_none() {
            Vec::new()
        } else {
            selected
                .par_iter()
                .map(|(cleaner, option)| self.walk_roots(option, vars_of(cleaner), cancel))
                .collect()
        };
        let (shared, deep_roots) = if deep.is_empty() {
            (SharedWalks::default(), &[][..])
        } else {
            let walked = plain.iter().filter_map(|(index, _)| walk_roots.get(*index));
            (
                Self::claims(walked.flatten(), &request.deep_roots),
                &request.deep_roots[..],
            )
        };
        let no_projects = ProjectListing::default();
        let scan_one = |(cleaner, option): &(&Cleaner, &CleanerOption),
                        listing: &DeepListing,
                        projects: &ProjectListing,
                        index: Option<&Indexes>| {
            self.scan_option(
                cleaner,
                option,
                vars_of(cleaner),
                &Walks {
                    deep: listing,
                    shared: &shared,
                    index,
                    projects,
                },
                events,
                cancel,
            )
        };
        // Plain options that walk no folder cannot use the index: they scan while it builds,
        // so progress starts at once.
        let (early, plain): (Vec<_>, Vec<_>) = plain
            .into_iter()
            .partition(|(index, _)| walk_roots.get(*index).is_none_or(Vec::is_empty));
        let (early, indexes) = rayon::join(
            || {
                let none = DeepListing::default();
                early
                    .par_iter()
                    .map(|(position, entry)| {
                        (*position, scan_one(entry, &none, &no_projects, None))
                    })
                    .collect::<Vec<_>>()
            },
            || {
                self.index(
                    walk_roots
                        .iter()
                        .flatten()
                        .chain(deep_roots)
                        .chain(project_roots),
                    events,
                    cancel,
                )
            },
        );
        let index = indexes.as_ref().filter(|indexes| !indexes.is_empty());
        let (plain, (listing, found)) = rayon::join(
            || {
                let none = DeepListing::default();
                plain
                    .par_iter()
                    .map(|(position, entry)| {
                        (*position, scan_one(entry, &none, &no_projects, index))
                    })
                    .collect::<Vec<_>>()
            },
            || {
                rayon::join(
                    || {
                        if deep.is_empty() {
                            DeepListing::default()
                        } else {
                            DeepListing::walk(&request.deep_roots, &shared, index, cancel)
                        }
                    },
                    || discover(&specs, &request.projects, index, cancel),
                )
            },
        );
        let projects = projects
            .par_iter()
            .map(|(position, entry)| {
                let none = DeepListing::default();
                (*position, scan_one(entry, &none, &found, index))
            })
            .collect::<Vec<_>>();
        let deep = if deep.is_empty() {
            Vec::new()
        } else {
            let listing = listing.with(shared.finish(index, cancel));
            deep.par_iter()
                .map(|(position, entry)| {
                    (*position, scan_one(entry, &listing, &no_projects, index))
                })
                .collect::<Vec<_>>()
        };
        let results = in_rule_order([early, plain, deep, projects]);
        let issues = cleaners
            .iter()
            .filter_map(|cleaner| resolved.get(cleaner.id.as_str()))
            .flat_map(|r| r.issues.iter().cloned());
        report(
            issues,
            results.into_iter().map(|(_, result)| result),
            events,
            cancel,
        )
    }

    /// The options `request` selects, in rule order.
    fn selected(&self, request: &ScanRequest) -> Vec<(&Cleaner, &CleanerOption)> {
        self.rules
            .cleaners
            .iter()
            .flat_map(|cleaner| cleaner.options.iter().map(move |option| (cleaner, option)))
            .filter(|(cleaner, option)| request.selection.includes(&cleaner.id, &option.id))
            .collect()
    }

    /// Indexes the NTFS volumes holding `roots`, when the scanner can read volumes.
    fn index<'a>(
        &self,
        roots: impl Iterator<Item = &'a PathBuf>,
        events: Option<&Sender<ScanEvent>>,
        cancel: &CancelToken,
    ) -> Option<Indexes> {
        let volumes = self.volumes.as_deref()?;
        let (indexes, outcomes) = Indexes::build(
            volumes,
            letters_of(roots),
            &mut |letter| {
                if let Some(events) = events {
                    events
                        .send(ScanEvent::VolumeIndexing {
                            volume: format!("{letter}:"),
                        })
                        .ok();
                }
            },
            cancel,
        );
        if let Some(events) = events {
            for outcome in outcomes {
                events
                    .send(ScanEvent::VolumeIndexed {
                        volume: format!("{}:", outcome.letter),
                        millis: u64::try_from(outcome.elapsed.as_millis()).unwrap_or(u64::MAX),
                        entries: outcome.result.as_ref().ok().map(|(entries, _)| *entries),
                        unreadable: outcome
                            .result
                            .as_ref()
                            .map_or(0, |(_, unreadable)| *unreadable),
                        walked_because: outcome.result.err(),
                    })
                    .ok();
            }
        }
        Some(indexes)
    }

    /// Claims the folders among `walked` (walk roots of plain options) inside `deep_roots`.
    fn claims<'a>(
        walked: impl Iterator<Item = &'a PathBuf>,
        deep_roots: &[PathBuf],
    ) -> SharedWalks {
        if deep_roots.is_empty() {
            return SharedWalks::default();
        }
        let roots: Vec<String> = deep_roots.iter().map(|root| path_key(root)).collect();
        SharedWalks::new(
            walked
                .filter(|path| {
                    let key = path_key(path);
                    roots
                        .iter()
                        .any(|root| *root == key || is_below(&key, root))
                })
                .cloned()
                .collect::<Vec<_>>(),
        )
    }

    /// The folders the walk actions of `option` will walk, for claiming before the scan.
    fn walk_roots(
        &self,
        option: &CleanerOption,
        vars: &VarValues,
        cancel: &CancelToken,
    ) -> Vec<PathBuf> {
        if !option.unsupported_commands().is_empty() {
            return Vec::new();
        }
        let mut roots = Vec::new();
        for action in &option.actions {
            let walks = matches!(
                action.search,
                Some(Search::WalkFiles | Search::WalkAll | Search::WalkTop)
            );
            let Some(template) = action.path.as_ref() else {
                continue;
            };
            if !walks
                || matches!(
                    action.kind,
                    ActionKind::WinReg { .. } | ActionKind::Native(_)
                )
                || is_unix_style(template.raw())
            {
                continue;
            }
            let Ok(expanded) = expand(template, vars, &self.env) else {
                continue;
            };
            for path in expanded {
                Searcher::new(cancel).glob(&path.pattern, &mut |found| {
                    if found.kind == ItemKind::Dir {
                        roots.push(found.path);
                    }
                });
            }
        }
        roots
    }

    fn resolve_vars(&self, cleaner: &Cleaner, cancel: &CancelToken) -> Resolved {
        let mut resolved = Resolved::default();
        let none = VarValues::new();
        for var in &cleaner.vars {
            let mut values: Vec<String> = Vec::new();
            let mut push = |value: String| {
                if !values.iter().any(|v| v.eq_ignore_ascii_case(&value)) {
                    values.push(value);
                }
            };
            for value in &var.values {
                match value {
                    VarValue::Literal(template) | VarValue::Glob(template)
                        if is_unix_style(template.raw()) => {}
                    VarValue::Literal(template) | VarValue::Glob(template) => {
                        // Literal values may be path fragments; glob values are searched, so
                        // they must be absolute.
                        let result = if matches!(value, VarValue::Literal(_)) {
                            expand_text(template, &none, &self.env)
                        } else {
                            expand(template, &none, &self.env)
                        };
                        let expanded = match result {
                            Ok(expanded) => expanded,
                            Err(error) => {
                                resolved.issues.push(ScanIssue {
                                    cleaner: cleaner.id.clone(),
                                    option: None,
                                    path: template.raw().to_owned(),
                                    message: error.to_string(),
                                });
                                continue;
                            }
                        };
                        for path in expanded {
                            if matches!(value, VarValue::Literal(_)) {
                                push(path.path);
                                continue;
                            }
                            let mut searcher = Searcher::new(cancel);
                            searcher.glob(&path.pattern, &mut |found| {
                                push(normalize(&found.path.to_string_lossy()));
                            });
                            for (path, message) in searcher.problems {
                                resolved.issues.push(ScanIssue {
                                    cleaner: cleaner.id.clone(),
                                    option: None,
                                    path,
                                    message,
                                });
                            }
                        }
                    }
                    VarValue::WinReg { key, name } => match RegKeyPath::parse(key) {
                        Ok(key) => {
                            let name = name.as_deref().unwrap_or("");
                            if let Some(data) = self.registry.string_value(&key, name) {
                                push(data);
                            }
                        }
                        Err(error) => resolved.issues.push(ScanIssue {
                            cleaner: cleaner.id.clone(),
                            option: None,
                            path: key.clone(),
                            message: error.to_string(),
                        }),
                    },
                }
            }
            resolved.vars.insert(var.name.clone(), values);
        }
        resolved
    }

    /// The cleaners that have at least one thing to act on, found without measuring: each
    /// cleaner stops at its first item (BleachBit's `auto_hide`). The app uses it before the
    /// first scan to list only the installed applications. Unsupported options and deep
    /// searches are skipped; an option with a native command counts as present, since
    /// estimating it can be slow. Returns early, with what it found so far, on `cancel`.
    #[must_use]
    pub fn present(&self, cancel: &CancelToken) -> BTreeSet<CleanerId> {
        self.rules
            .cleaners
            .par_iter()
            .filter(|cleaner| !cancel.is_cancelled() && self.has_items(cleaner, cancel))
            .map(|cleaner| cleaner.id.clone())
            .collect()
    }

    fn has_items(&self, cleaner: &Cleaner, cancel: &CancelToken) -> bool {
        let vars = self.resolve_vars(cleaner, cancel).vars;
        for option in &cleaner.options {
            if !option.unsupported_commands().is_empty() || !self.detected(option, &vars, cancel) {
                continue;
            }
            for action in &option.actions {
                if cancel.is_cancelled() {
                    return false;
                }
                match (&action.kind, action.search) {
                    // A deep or project search is as present as its roots, and searching them
                    // here would cost a whole scan.
                    (ActionKind::Native(_), _) | (_, Some(Search::Deep | Search::Project)) => {
                        return true;
                    }
                    _ => {}
                }
                // A token of its own stops the search at the first item.
                let first = CancelToken::new();
                let mut collector = Collector {
                    stop: Some(first.clone()),
                    ..Collector::default()
                };
                let mut searcher = Searcher::new(&first);
                let (deep, shared) = (DeepListing::default(), SharedWalks::default());
                let projects = ProjectListing::default();
                self.scan_action(
                    action,
                    &vars,
                    &Walks {
                        deep: &deep,
                        shared: &shared,
                        index: None,
                        projects: &projects,
                    },
                    &mut collector,
                    &mut searcher,
                );
                if !collector.items.is_empty() {
                    return true;
                }
            }
        }
        false
    }

    fn scan_option(
        &self,
        cleaner: &Cleaner,
        option: &CleanerOption,
        vars: &VarValues,
        walks: &Walks<'_>,
        events: Option<&Sender<ScanEvent>>,
        cancel: &CancelToken,
    ) -> Option<OptionResult> {
        if cancel.is_cancelled() {
            return None;
        }
        if let Some(events) = events {
            events
                .send(ScanEvent::OptionStarted {
                    cleaner: cleaner.id.clone(),
                    option: option.id.clone(),
                })
                .ok();
        }

        let mut collector = Collector {
            reporter: events.map(|events| Reporter {
                events: events.clone(),
                cleaner: cleaner.id.clone(),
                option: option.id.clone(),
                last: Instant::now(),
            }),
            ..Collector::default()
        };
        let mut issues = Vec::new();
        let unsupported: Vec<String> = option
            .unsupported_commands()
            .into_iter()
            .map(str::to_owned)
            .collect();
        let status = if !unsupported.is_empty() {
            OptionStatus::Unsupported {
                commands: unsupported,
            }
        } else if !self.detected(option, vars, cancel) {
            // Not installed: nothing to measure and nothing to report.
            OptionStatus::Complete
        } else {
            let mut searcher = Searcher::new(cancel)
                .sharing(walks.shared)
                .indexed(walks.index);
            for action in &option.actions {
                if cancel.is_cancelled() {
                    return None;
                }
                self.scan_action(action, vars, walks, &mut collector, &mut searcher);
            }
            if cancel.is_cancelled() {
                return None;
            }
            issues.extend(
                searcher
                    .problems
                    .into_iter()
                    .map(|(path, message)| ScanIssue {
                        cleaner: cleaner.id.clone(),
                        option: Some(option.id.clone()),
                        path,
                        message,
                    }),
            );
            OptionStatus::Complete
        };

        let spread = collector.settle_links(&cleaner.id, &option.id);
        let (files, bytes) = (collector.files, ByteSize(collector.bytes));
        let items = collector.items;
        let artifacts = collector.artifacts;
        if let Some(events) = events {
            events
                .send(ScanEvent::OptionFinished {
                    cleaner: cleaner.id.clone(),
                    option: option.id.clone(),
                    files,
                    bytes,
                })
                .ok();
        }
        let scan = OptionScan {
            cleaner: cleaner.id.clone(),
            option: option.id.clone(),
            status,
            items,
            files,
            bytes,
            artifacts,
        };
        Some(OptionResult {
            scan,
            issues,
            spread,
        })
    }

    /// Resolves one action and adds what it finds to `collector`.
    fn scan_action(
        &self,
        action: &Action,
        vars: &VarValues,
        walks: &Walks<'_>,
        collector: &mut Collector,
        searcher: &mut Searcher<'_>,
    ) {
        if let ActionKind::Native(command) = action.kind {
            self.native_item(command, collector, searcher);
            return;
        }
        if action.search == Some(Search::Project) {
            Self::project_items(action, walks, collector, searcher);
            return;
        }
        let operation = match &action.kind {
            ActionKind::Delete | ActionKind::WinReg { .. } => Operation::Delete,
            ActionKind::Json { address } => Operation::Edit(Edit::Json {
                address: address.clone(),
            }),
            ActionKind::Ini { section, parameter } => Operation::Edit(Edit::Ini {
                section: section.clone(),
                parameter: parameter.clone(),
            }),
            ActionKind::OfficeRegistryModifications => {
                Operation::Edit(Edit::OfficeRegistryModifications)
            }
            other => Operation::Modify {
                command: other.command().to_owned(),
            },
        };
        let expanded = match (&action.path, action.search) {
            (_, Some(Search::Deep | Search::Project)) | (None, _) => Vec::new(),
            // Unix-style paths (`~/…`, `/…`, `$XDG_…`) in actions without an
            // `os` attribute can never exist on Windows: not applicable, not an issue.
            (Some(template), _) if is_unix_style(template.raw()) => return,
            (Some(template), _) => match if matches!(action.kind, ActionKind::WinReg { .. }) {
                // Registry key paths are not file-system paths.
                expand_text(template, vars, &self.env)
            } else {
                expand(template, vars, &self.env)
            } {
                Ok(expanded) => expanded,
                Err(error) => {
                    searcher
                        .problems
                        .push((template.raw().to_owned(), error.to_string()));
                    return;
                }
            },
        };
        if let ActionKind::WinReg { name } = &action.kind {
            for path in &expanded {
                self.registry_item(&path.path, name.as_deref(), collector, searcher);
            }
            return;
        }
        let Some(exclusions) = self.exclusions(action, vars, searcher) else {
            return;
        };
        let accept = |found: &Found| {
            keep(&action.filter, &found.path, found.kind)
                && !excluded(&exclusions, &found.path, found.kind)
        };
        let mut add = |found: Found| {
            collector.push_found(
                Item {
                    target: Target::Path { path: found.path },
                    kind: found.kind,
                    bytes: found.bytes,
                    operation: operation.clone(),
                },
                found.hard_links,
            );
        };
        if action.search == Some(Search::Deep) {
            // The listing is shared: copy only what the action keeps.
            searcher.deep(walks.deep, &mut |found| {
                if accept(found) {
                    add(found.clone());
                }
            });
            return;
        }
        let mut emit = |found: Found| {
            if accept(&found) {
                add(found);
            }
        };
        for path in expanded {
            match action.search {
                Some(Search::File) => searcher.file(Path::new(&path.path), &mut emit),
                Some(Search::Glob) => searcher.glob(&path.pattern, &mut emit),
                Some(Search::WalkFiles) => searcher.walk(&path.pattern, Walk::Files, &mut emit),
                Some(Search::WalkAll) => searcher.walk(&path.pattern, Walk::All, &mut emit),
                Some(Search::WalkTop) => searcher.walk(&path.pattern, Walk::Top, &mut emit),
                Some(Search::Obsolete) => searcher.obsolete(Path::new(&path.path), &mut emit),
                Some(Search::Deep | Search::Project) | None => {}
            }
        }
    }

    /// The artifacts discovery found for a `flushr.project` action: each folder with
    /// everything in it, the folder last, measured on its own.
    fn project_items(
        action: &Action,
        walks: &Walks<'_>,
        collector: &mut Collector,
        searcher: &mut Searcher<'_>,
    ) {
        searcher.problems.extend(walks.projects.take_problems());
        let key = ProjectSpec::key(action);
        for found in walks
            .projects
            .found
            .iter()
            .filter(|found| found.action == key)
        {
            let (files, bytes) = (collector.files, collector.bytes);
            collector.artifact = Some(collector.artifacts.len());
            searcher.walk_dir(&found.target, Walk::Top, &mut |entry| {
                collector.push_found(
                    Item {
                        target: Target::Path { path: entry.path },
                        kind: entry.kind,
                        bytes: entry.bytes,
                        operation: Operation::Delete,
                    },
                    entry.hard_links,
                );
            });
            collector.artifacts.push(Artifact {
                path: found.target.clone(),
                project: found.project.clone(),
                files: collector.files - files,
                bytes: ByteSize(collector.bytes - bytes),
                last_activity: walks.projects.last_activity(&found.project),
            });
            collector.artifact = None;
        }
    }

    /// Whether the option's application is present: always when it has no detection entries,
    /// otherwise when any entry matches. Failures to evaluate an entry count as no match.
    fn detected(&self, option: &CleanerOption, vars: &VarValues, cancel: &CancelToken) -> bool {
        if option.detect.is_empty() {
            return true;
        }
        option.detect.iter().any(|detection| match detection {
            Detection::RegistryKey(raw) => {
                RegKeyPath::parse(raw).is_ok_and(|key| self.registry.key_exists(&key))
            }
            Detection::Path(template) => expand(template, vars, &self.env).is_ok_and(|expanded| {
                expanded.iter().any(|path| {
                    let mut found = false;
                    Searcher::new(cancel).glob(&path.pattern, &mut |_| found = true);
                    found
                })
            }),
        })
    }

    /// Expands and compiles the action's exclusions. An exclusion that cannot be expanded
    /// makes the whole action unsafe to scan: it is reported and the action skipped (`None`).
    fn exclusions<'a>(
        &self,
        action: &'a Action,
        vars: &VarValues,
        searcher: &mut Searcher<'_>,
    ) -> Option<Vec<Excluded<'a>>> {
        let mut compiled = Vec::new();
        for exclusion in &action.filter.exclude {
            let raw = exclusion.path.raw();
            let expanded = match expand(&exclusion.path, vars, &self.env) {
                Ok(expanded) => expanded,
                Err(error) => {
                    searcher.problems.push((raw.to_owned(), error.to_string()));
                    return None;
                }
            };
            for path in expanded {
                match glob::Pattern::new(&path.pattern) {
                    Ok(pattern) => compiled.push(Excluded {
                        path: pattern,
                        names: &exclusion.names,
                    }),
                    Err(error) => {
                        searcher.problems.push((raw.to_owned(), error.to_string()));
                        return None;
                    }
                }
            }
        }
        Some(compiled)
    }

    fn registry_item(
        &self,
        raw: &str,
        name: Option<&str>,
        collector: &mut Collector,
        searcher: &mut Searcher<'_>,
    ) {
        let key = match RegKeyPath::parse(raw) {
            Ok(key) => key,
            Err(error) => {
                searcher.problems.push((raw.to_owned(), error.to_string()));
                return;
            }
        };
        let (exists, kind) = match name {
            Some(name) => (
                self.registry.value_exists(&key, name),
                ItemKind::RegistryValue,
            ),
            None => (self.registry.key_exists(&key), ItemKind::RegistryKey),
        };
        if exists {
            collector.push(Item {
                target: Target::Registry {
                    key: key.to_string(),
                    value: name.map(str::to_owned),
                },
                kind,
                bytes: 0,
                operation: Operation::Delete,
            });
        }
    }
}

/// Results of the scan phases back in rule order, as before the split.
fn in_rule_order<T>(phases: [Vec<(usize, T)>; 4]) -> Vec<(usize, T)> {
    let mut results: Vec<(usize, T)> = phases.into_iter().flatten().collect();
    results.sort_by_key(|(index, _)| *index);
    results
}

/// What scanning one option gives.
#[derive(Debug)]
struct OptionResult {
    scan: OptionScan,
    issues: Vec<ScanIssue>,
    /// Hard-linked files whose links the option does not hold alone.
    spread: Vec<Spread>,
}

/// A hard-linked file an option holds only some links of, or holds in several artifacts.
#[derive(Debug)]
struct Spread {
    /// Volume and file record.
    file: (char, u32),
    /// Its links in all.
    links: u16,
    /// Its size.
    bytes: u64,
    /// Its link paths (case-folded) by holder.
    holders: Vec<(Holder, Vec<String>)>,
}

/// The report of a scan from its variable issues and option results; sends `Finished`.
fn report(
    issues: impl Iterator<Item = ScanIssue>,
    results: impl Iterator<Item = Option<OptionResult>>,
    events: Option<&Sender<ScanEvent>>,
    cancel: &CancelToken,
) -> ScanReport {
    let mut report = ScanReport::default();
    report.issues.extend(issues);
    let mut spread = Vec::new();
    for result in results.flatten() {
        report.options.push(result.scan);
        report.issues.extend(result.issues);
        spread.extend(result.spread);
    }
    report.shared = shared_links(spread);
    report.cancelled = cancel.is_cancelled();
    if let Some(events) = events {
        events
            .send(ScanEvent::Finished {
                cancelled: report.cancelled,
            })
            .ok();
    }
    report
}

/// Groups, by holder set, the spread files whose links all turned up across the options. A
/// link path listed by several options makes each of them a holder.
fn shared_links(spread: Vec<Spread>) -> Vec<SharedLinks> {
    struct File {
        links: u16,
        bytes: u64,
        holders: BTreeSet<Holder>,
        paths: HashSet<String>,
    }
    let mut files: HashMap<(char, u32), File> = HashMap::new();
    for part in spread {
        let file = files.entry(part.file).or_insert_with(|| File {
            links: part.links,
            bytes: part.bytes,
            holders: BTreeSet::new(),
            paths: HashSet::new(),
        });
        for (holder, paths) in part.holders {
            file.holders.insert(holder);
            file.paths.extend(paths);
        }
    }
    let mut groups: BTreeMap<Vec<Holder>, (u64, u64)> = BTreeMap::new();
    for file in files.into_values() {
        if file.paths.len() >= usize::from(file.links) && file.holders.len() > 1 {
            let group = groups
                .entry(file.holders.into_iter().collect())
                .or_default();
            group.0 += 1;
            group.1 = group.1.saturating_add(file.bytes);
        }
    }
    groups
        .into_iter()
        .map(|(holders, (files, bytes))| SharedLinks {
            holders,
            files,
            bytes: ByteSize(bytes),
        })
        .collect()
}

/// The resolved variables of `cleaner` (none when it has no entry).
fn vars_in<'a>(resolved: &'a HashMap<&str, Resolved>, cleaner: &Cleaner) -> &'a VarValues {
    match resolved.get(cleaner.id.as_str()) {
        Some(r) => &r.vars,
        None => empty_vars(),
    }
}

fn empty_vars() -> &'static VarValues {
    static EMPTY: std::sync::OnceLock<VarValues> = std::sync::OnceLock::new();
    EMPTY.get_or_init(VarValues::new)
}

/// Whether a raw CleanerML path is written for Unix (`~`, `/` or a single-`$`
/// shell variable) and therefore cannot apply on Windows.
fn is_unix_style(raw: &str) -> bool {
    raw.starts_with('~') || raw.starts_with('/') || (raw.starts_with('$') && !raw.starts_with("$$"))
}

/// Items of one option, deduplicated case-insensitively (first occurrence wins).
/// The listings a scan shares between its searches.
#[derive(Debug, Clone, Copy)]
struct Walks<'a> {
    /// What deep searches filter.
    deep: &'a DeepListing,
    /// Folders claimed by walk searches.
    shared: &'a SharedWalks,
    /// NTFS indexes of the scan, when any could be built.
    index: Option<&'a Indexes>,
    /// What project searches found.
    projects: &'a ProjectListing,
}

/// Whether an option has a `search="deep"` action.
fn has_deep(option: &CleanerOption) -> bool {
    option
        .actions
        .iter()
        .any(|action| action.search == Some(Search::Deep))
}

/// Whether an option has a `flushr.project` action.
fn has_project(option: &CleanerOption) -> bool {
    option
        .actions
        .iter()
        .any(|action| action.search == Some(Search::Project))
}

#[derive(Debug, Default)]
struct Collector {
    items: Vec<Item>,
    /// Project artifacts, for `flushr.project` options.
    artifacts: Vec<Artifact>,
    seen: HashSet<String>,
    /// Files among `items`.
    files: u64,
    /// Reclaimable bytes among `items`.
    bytes: u64,
    /// Files with several hard links met so far, by volume and file record.
    linked: HashMap<(char, u32), Linked>,
    /// The artifact being collected, by its index in `artifacts`, for project options.
    artifact: Option<usize>,
    /// Cancelled at the first item, when only presence matters.
    stop: Option<CancelToken>,
    /// Sends the counts so far while the option collects.
    reporter: Option<Reporter>,
}

/// A hard-linked file among an option's items.
#[derive(Debug)]
struct Linked {
    /// Its links in all.
    links: u16,
    /// Its size.
    bytes: u64,
    /// Its items, by the artifact holding them (`None` outside project options). The first
    /// item carries the bytes when one holder has every link.
    holders: Vec<(Option<usize>, Vec<usize>)>,
}

/// Where and how often a [`Collector`] reports its counts.
#[derive(Debug)]
struct Reporter {
    events: Sender<ScanEvent>,
    cleaner: CleanerId,
    option: OptionId,
    last: Instant,
}

impl Reporter {
    /// The clock is read once per this many items.
    const EVERY: usize = 64;
    /// At most one report per option in this time.
    const INTERVAL: Duration = Duration::from_millis(100);
}

impl Collector {
    /// Pushes a found entry. A file with several hard links frees its bytes only when every
    /// link goes, so it counts 0 bytes until [`Self::settle_links`] finds all its links here.
    fn push_found(&mut self, mut item: Item, hard_links: Option<HardLinks>) {
        let Some(links) = hard_links
            .filter(|_| item.kind == ItemKind::File && item.operation == Operation::Delete)
        else {
            self.push(item);
            return;
        };
        let bytes = std::mem::take(&mut item.bytes);
        let index = self.items.len();
        if self.push(item) {
            let holder = self.artifact;
            let entry = self
                .linked
                .entry((links.volume, links.record))
                .or_insert(Linked {
                    links: links.count,
                    bytes,
                    holders: Vec::new(),
                });
            match entry
                .holders
                .iter_mut()
                .find(|(artifact, _)| *artifact == holder)
            {
                Some((_, items)) => items.push(index),
                None => entry.holders.push((holder, vec![index])),
            }
        }
    }

    /// Gives each hard-linked file its bytes, once, when one holder (the option, or one of
    /// its artifacts) has all its links; returns the others, for the scan to match across
    /// options.
    fn settle_links(&mut self, cleaner: &CleanerId, option: &OptionId) -> Vec<Spread> {
        let mut spread = Vec::new();
        for (file, linked) in std::mem::take(&mut self.linked) {
            if let [(artifact, items)] = linked.holders.as_slice()
                && items.len() >= usize::from(linked.links)
            {
                if let Some(item) = items.first().and_then(|first| self.items.get_mut(*first)) {
                    item.bytes = linked.bytes;
                    self.bytes = self.bytes.saturating_add(linked.bytes);
                }
                if let Some(artifact) = artifact.and_then(|index| self.artifacts.get_mut(index)) {
                    artifact.bytes = ByteSize(artifact.bytes.0.saturating_add(linked.bytes));
                }
                continue;
            }
            let holders = linked
                .holders
                .into_iter()
                .map(|(artifact, items)| {
                    let holder = Holder {
                        cleaner: cleaner.clone(),
                        option: option.clone(),
                        artifact: artifact
                            .and_then(|index| self.artifacts.get(index))
                            .map(|artifact| artifact.path.clone()),
                    };
                    let paths = items
                        .iter()
                        .filter_map(|index| self.items.get(*index))
                        .filter_map(|item| match &item.target {
                            Target::Path { path } => {
                                Some(normalize(&path.to_string_lossy()).to_lowercase())
                            }
                            _ => None,
                        })
                        .collect();
                    (holder, paths)
                })
                .collect();
            spread.push(Spread {
                file,
                links: linked.links,
                bytes: linked.bytes,
                holders,
            });
        }
        spread
    }

    /// Adds `item` unless the option already has it; whether it was added.
    fn push(&mut self, item: Item) -> bool {
        let key = match &item.target {
            Target::Path { path } => {
                let path = normalize(&path.to_string_lossy()).to_lowercase();
                match &item.operation {
                    // Several edits or row cleaners of one file are distinct items.
                    Operation::Edit(edit) => format!("{path}\u{0}{edit:?}"),
                    Operation::Modify { command } => format!("{path}\u{0}{command}"),
                    Operation::Delete => path,
                }
            }
            Target::Registry { key, value } => {
                format!("{key}\u{0}{}", value.as_deref().unwrap_or("\u{1}")).to_lowercase()
            }
            Target::Native { command } => format!("native\u{0}{command}"),
        };
        if !self.seen.insert(key) {
            return false;
        }
        if item.kind == ItemKind::File {
            self.files += 1;
        }
        if item.kind == ItemKind::Native
            || (item.kind == ItemKind::File && item.operation == Operation::Delete)
        {
            self.bytes = self.bytes.saturating_add(item.bytes);
        }
        self.items.push(item);
        if let Some(stop) = &self.stop {
            stop.cancel();
        }
        self.report();
        true
    }

    /// Sends the counts so far when the reporter's interval passed.
    fn report(&mut self) {
        let Some(reporter) = self.reporter.as_mut() else {
            return;
        };
        if !self.items.len().is_multiple_of(Reporter::EVERY)
            || reporter.last.elapsed() < Reporter::INTERVAL
        {
            return;
        }
        reporter.last = Instant::now();
        reporter
            .events
            .send(ScanEvent::OptionProgress {
                cleaner: reporter.cleaner.clone(),
                option: reporter.option.clone(),
                files: self.files,
                bytes: ByteSize(self.bytes),
            })
            .ok();
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use crossbeam_channel::unbounded;
    use flushr_core::rules::{CleanerId, OptionId};
    use flushr_core::size::ByteSize;

    use super::{Collector, Reporter, Spread, is_unix_style, shared_links};
    use crate::model::{Artifact, Holder, Item, ItemKind, Operation, ScanEvent, Target};
    use crate::search::HardLinks;

    fn file(index: usize) -> Item {
        Item {
            target: Target::Path {
                path: PathBuf::from(format!(r"C:\Cache\{index}.tmp")),
            },
            kind: ItemKind::File,
            bytes: 10,
            operation: Operation::Delete,
        }
    }

    fn linked(record: u32, count: u16) -> HardLinks {
        HardLinks {
            volume: 'C',
            record,
            count,
        }
    }

    #[test]
    fn hard_linked_files_count_once_when_all_their_links_go() {
        let mut collector = Collector::default();
        // Record 7 has both its links here: its 10 bytes count once, on its first item.
        collector.push_found(file(1), Some(linked(7, 2)));
        collector.push_found(file(2), Some(linked(7, 2)));
        // Record 8 has a link outside the option: deleting this one frees nothing.
        collector.push_found(file(3), Some(linked(8, 2)));
        // The same path again changes nothing.
        collector.push_found(file(3), Some(linked(8, 2)));
        collector.push_found(file(4), None);
        let spread = settle(&mut collector);
        assert_eq!(collector.files, 4);
        assert_eq!(collector.bytes, 20);
        let bytes: Vec<u64> = collector.items.iter().map(|item| item.bytes).collect();
        assert_eq!(bytes, [10, 0, 0, 10]);
        // Record 8 is handed on, with the one path the option holds.
        assert_eq!(spread.len(), 1);
        assert_eq!(spread[0].file, ('C', 8));
        assert_eq!(spread[0].holders[0].1, [r"c:\cache\3.tmp"]);
    }

    fn settle(collector: &mut Collector) -> Vec<Spread> {
        collector.settle_links(&CleanerId::new("pnpm"), &OptionId::new("store"))
    }

    fn holder(option: &str, artifact: Option<&str>) -> Holder {
        Holder {
            cleaner: CleanerId::new("c"),
            option: OptionId::new(option),
            artifact: artifact.map(PathBuf::from),
        }
    }

    fn spread(record: u32, links: u16, holders: &[(Holder, &[&str])]) -> Spread {
        Spread {
            file: ('C', record),
            links,
            bytes: 100,
            holders: holders
                .iter()
                .map(|(holder, paths)| {
                    (
                        holder.clone(),
                        paths.iter().map(|path| (*path).to_owned()).collect(),
                    )
                })
                .collect(),
        }
    }

    #[test]
    fn links_spread_over_options_are_grouped_by_holders() {
        let (store, project) = (
            holder("store", None),
            holder("node_modules", Some(r"C:\p\nm")),
        );
        let other = holder("node_modules", Some(r"C:\q\nm"));
        let groups = shared_links(vec![
            // Records 1 and 2: one link in the store, one in a project.
            spread(1, 2, &[(store.clone(), &["s1"])]),
            spread(2, 2, &[(store.clone(), &["s2"])]),
            spread(1, 2, &[(project.clone(), &["p1"])]),
            spread(2, 2, &[(project.clone(), &["p2"])]),
            // Record 3: a third link nobody holds.
            spread(3, 3, &[(store.clone(), &["s3"])]),
            spread(3, 3, &[(project.clone(), &["p3"])]),
            // Record 4: two projects of one option.
            spread(
                4,
                2,
                &[(project.clone(), &["p4"]), (other.clone(), &["q4"])],
            ),
            // Record 5: one path listed by two options is one link, not two.
            spread(5, 2, &[(store.clone(), &["x5"])]),
            spread(5, 2, &[(project.clone(), &["x5"])]),
        ]);
        let mut both = vec![store, project.clone()];
        both.sort();
        let mut projects = vec![project, other];
        projects.sort();
        assert_eq!(groups.len(), 2);
        let group = |holders: &[Holder]| groups.iter().find(|group| group.holders == holders);
        let pair = group(&both).unwrap();
        assert_eq!((pair.files, pair.bytes.0), (2, 200));
        let two = group(&projects).unwrap();
        assert_eq!((two.files, two.bytes.0), (1, 100));
    }

    #[test]
    fn an_artifact_counts_the_links_it_holds_alone() {
        let mut collector = Collector::default();
        for (index, path) in [r"C:\p\nm", r"C:\q\nm"].into_iter().enumerate() {
            collector.artifact = Some(index);
            // Record 7: both links in the first artifact. Record 8: one link in each.
            let record = if index == 0 { 7 } else { 8 };
            collector.push_found(file(index * 10 + 1), Some(linked(record, 2)));
            collector.push_found(
                file(index * 10 + 2),
                Some(linked(if index == 0 { 7 } else { 9 }, 2)),
            );
            collector.push_found(file(index * 10 + 3), Some(linked(8, 2)));
            collector.artifacts.push(Artifact {
                path: PathBuf::from(path),
                project: PathBuf::from(path),
                files: 3,
                bytes: ByteSize(0),
                last_activity: None,
            });
        }
        collector.artifact = None;
        let spread = settle(&mut collector);
        assert_eq!(collector.artifacts[0].bytes.0, 10);
        assert_eq!(collector.artifacts[1].bytes.0, 0);
        assert_eq!(collector.bytes, 10);
        // Records 8 (in both artifacts) and 9 (a link elsewhere) are handed on.
        let mut files: Vec<_> = spread
            .iter()
            .map(|part| (part.file.1, part.holders.len()))
            .collect();
        files.sort_unstable();
        assert_eq!(files, [(8, 2), (9, 1)]);
    }

    #[test]
    fn hard_links_matter_only_for_deleted_files() {
        let mut collector = Collector::default();
        let truncated = Item {
            operation: Operation::Modify {
                command: "sqlite.vacuum".to_owned(),
            },
            ..file(1)
        };
        collector.push_found(truncated, Some(linked(7, 2)));
        settle(&mut collector);
        assert_eq!(collector.items[0].bytes, 10);
        assert_eq!(collector.bytes, 0, "only deletions count, as before");
        assert!(collector.linked.is_empty());
    }

    #[test]
    fn collector_reports_counts_while_it_collects() {
        let (sender, receiver) = unbounded();
        let mut collector = Collector {
            reporter: Some(Reporter {
                events: sender,
                cleaner: CleanerId::new("chrome"),
                option: OptionId::new("cache"),
                last: Instant::now().checked_sub(Duration::from_secs(1)).unwrap(),
            }),
            ..Collector::default()
        };
        for index in 0..200 {
            collector.push(file(index));
        }
        // The first report goes out at item 64; the next ones wait for the interval.
        let events: Vec<ScanEvent> = receiver.try_iter().collect();
        assert_eq!(
            events,
            vec![ScanEvent::OptionProgress {
                cleaner: CleanerId::new("chrome"),
                option: OptionId::new("cache"),
                files: 64,
                bytes: ByteSize(640),
            }]
        );
        assert_eq!((collector.files, collector.bytes), (200, 2000));
    }

    #[test]
    fn collector_without_reporter_sends_nothing() {
        let mut collector = Collector::default();
        collector.push(file(1));
        collector.push(file(1));
        assert_eq!((collector.files, collector.bytes), (1, 10));
    }

    #[test]
    fn unix_style_paths_are_recognised() {
        assert!(is_unix_style("~/.cache/foo"));
        assert!(is_unix_style("/var/tmp"));
        assert!(is_unix_style("$XDG_CACHE_HOME/foo"));
        assert!(is_unix_style(r"$USERPROFILE\foo"));
        assert!(!is_unix_style(r"$$base$$\Cache"));
        assert!(!is_unix_style(r"%LocalAppData%\Temp"));
        assert!(!is_unix_style(r"C:\Temp"));
    }
}
