//! Runs a deletion plan, re-validating every item right before acting on it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use crossbeam_channel::Sender;
use flushr_core::rules::CleanerId;
use flushr_core::size::ByteSize;
use flushr_scan::{CancelToken, Item, ItemKind, Operation, RegKeyPath, Target};
use rayon::prelude::*;

use flushr_core::cookies::KeepList;

use flushr_core::rules::NativeCommand;

use crate::app_data;
use crate::cookie::{self, CookieError};
use crate::native::{NativeOps, NativeRun};
use crate::plan::{DeletionPlan, PlannedOption, refusal};
use crate::protect::ProtectedPaths;
use crate::registry::RegistryEditor;
use crate::report::{
    Blocked, FailReason, FlushEvent, FlushReport, ItemNote, OptionResult, Refused, SkipReason,
};
use crate::sqlite::{self, VacuumError};

/// Whether a flush changes anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Remove and modify items.
    Execute,
    /// Run every check but change nothing.
    DryRun,
}

/// Executes deletion plans.
#[derive(Debug)]
pub struct Flusher<'a> {
    protected: &'a ProtectedPaths,
    registry: &'a dyn RegistryEditor,
    keep: Result<KeepList, String>,
    native: Option<&'a dyn NativeOps>,
    links: LinkTally,
}

/// Hard-linked files met while flushing: a file frees its bytes when its last link goes.
/// Items run in parallel, so two links of one file may both read the same link count before
/// either is deleted; the tally keeps the first count read and the links deleted since.
#[derive(Debug, Default)]
struct LinkTally(std::sync::Mutex<HashMap<(u32, u64), (u32, u32)>>);

impl LinkTally {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<(u32, u64), (u32, u32)>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Notes a link about to be deleted.
    fn meet(&self, file: crate::os::links::Identity) {
        self.lock().entry(file.id).or_insert((file.links, 0));
    }

    /// Notes a deleted link; whether it was the file's last.
    fn delete(&self, file: crate::os::links::Identity) -> bool {
        let mut files = self.lock();
        let (links, deleted) = files.entry(file.id).or_insert((file.links, 0));
        *deleted += 1;
        *deleted >= *links
    }

    fn clear(&self) {
        self.lock().clear();
    }
}

/// What happened to one item.
enum Outcome {
    Done {
        freed: u64,
    },
    /// A native command: what it freed, whether it acted, and the parts it left alone.
    Native {
        acted: bool,
        freed: u64,
        skipped: Vec<ItemNote<SkipReason>>,
    },
    Skipped(SkipReason),
    Failed(FailReason),
    Refused(String),
}

/// What happened to one option.
enum OptionOutcome {
    NotStarted,
    Blocked(Blocked),
    Ran {
        result: OptionResult,
        refused: Vec<Refused>,
    },
}

impl<'a> Flusher<'a> {
    /// A flusher that refuses `protected` locations and edits the registry through `registry`.
    #[must_use]
    pub fn new(protected: &'a ProtectedPaths, registry: &'a dyn RegistryEditor) -> Self {
        Self {
            protected,
            registry,
            keep: Ok(KeepList::new()),
            native: None,
            links: LinkTally::default(),
        }
    }

    /// Runs native items (Recycle Bin, DNS cache, clipboard) through `ops`.
    /// Without it they are skipped as not available, so tests never touch
    /// the real Windows facilities.
    #[must_use]
    pub fn with_native(mut self, ops: &'a dyn NativeOps) -> Self {
        self.native = Some(ops);
        self
    }

    /// Uses `keep` for `cookie` items. An `Err` means the list could not be
    /// read: cookie items then fail and stay untouched. The default is an
    /// empty list, which deletes cookie databases whole.
    #[must_use]
    pub fn with_keep_list(mut self, keep: Result<KeepList, String>) -> Self {
        self.keep = keep;
        self
    }

    /// Runs the plan. `running` is a fresh running-application check: those
    /// sources are blocked even if they were not when the plan was built.
    ///
    /// Options run in parallel, items of an option in plan order. The native-only options of
    /// one source run one after another in plan order, so one command can prepare the next
    /// (stopped containers before the images they held) and one tool never gets two requests
    /// at once. Cancellation stops at the next item; work already done is reported.
    pub fn execute(
        &self,
        plan: &DeletionPlan,
        running: &BTreeMap<CleanerId, String>,
        mode: Mode,
        events: Option<&Sender<FlushEvent>>,
        cancel: &CancelToken,
    ) -> FlushReport {
        self.links.clear();
        let outcomes: Vec<OptionOutcome> = lanes(&plan.options)
            .par_iter()
            .flat_map_iter(|lane| {
                lane.iter()
                    .map(|planned| self.run_option(planned, running, mode, events, cancel))
                    .collect::<Vec<_>>()
            })
            .collect();

        let mut report = FlushReport {
            dry_run: mode == Mode::DryRun,
            blocked: plan.blocked.clone(),
            refused: plan.refused.clone(),
            ..FlushReport::default()
        };
        for outcome in outcomes {
            match outcome {
                OptionOutcome::NotStarted => {}
                OptionOutcome::Blocked(blocked) => {
                    if !report.blocked.iter().any(|b| b.cleaner == blocked.cleaner) {
                        report.blocked.push(blocked);
                    }
                }
                OptionOutcome::Ran { result, refused } => {
                    report.options.push(result);
                    report.refused.extend(refused);
                }
            }
        }
        report.cancelled = cancel.is_cancelled();
        send(
            events,
            FlushEvent::Finished {
                cancelled: report.cancelled,
            },
        );
        report
    }

    fn run_option(
        &self,
        planned: &PlannedOption,
        running: &BTreeMap<CleanerId, String>,
        mode: Mode,
        events: Option<&Sender<FlushEvent>>,
        cancel: &CancelToken,
    ) -> OptionOutcome {
        if cancel.is_cancelled() {
            return OptionOutcome::NotStarted;
        }
        if let Some(reason) = running.get(&planned.cleaner) {
            return OptionOutcome::Blocked(Blocked {
                cleaner: planned.cleaner.clone(),
                reason: reason.clone(),
            });
        }
        send(
            events,
            FlushEvent::OptionStarted {
                cleaner: planned.cleaner.clone(),
                option: planned.option.clone(),
            },
        );
        let mut result = OptionResult::new(planned.cleaner.clone(), planned.option.clone());
        let mut refused = Vec::new();
        let outcomes = self.run_items(&planned.items, mode, cancel);
        for (item, outcome) in planned.items.iter().zip(outcomes) {
            match outcome {
                None => {}
                Some(Outcome::Done { freed }) => {
                    result.deleted += 1;
                    result.freed = ByteSize(result.freed.0.saturating_add(freed));
                }
                Some(Outcome::Native {
                    acted,
                    freed,
                    skipped,
                }) => {
                    if acted {
                        result.deleted += 1;
                        result.freed = ByteSize(result.freed.0.saturating_add(freed));
                    }
                    result.skipped.extend(skipped);
                }
                Some(Outcome::Skipped(reason)) => result.skipped.push(ItemNote {
                    target: item.target.clone(),
                    reason,
                }),
                Some(Outcome::Failed(reason)) => result.failed.push(ItemNote {
                    target: item.target.clone(),
                    reason,
                }),
                Some(Outcome::Refused(reason)) => refused.push(Refused {
                    cleaner: planned.cleaner.clone(),
                    option: planned.option.clone(),
                    target: item.target.clone(),
                    reason,
                }),
            }
        }
        send(
            events,
            FlushEvent::OptionFinished {
                cleaner: planned.cleaner.clone(),
                option: planned.option.clone(),
                freed: result.freed,
                deleted: result.deleted,
            },
        );
        OptionOutcome::Ran { result, refused }
    }

    /// Runs the items of one option; the outcome of each item is at its index (`None` when
    /// cancellation stopped before it).
    ///
    /// Deleted files and links run in parallel. Any other item that is not a folder runs
    /// alone, in plan order, after the deletions planned before it. Folders go last, deepest
    /// first: folders of one depth cannot contain each other, so each depth runs in parallel.
    fn run_items(&self, items: &[Item], mode: Mode, cancel: &CancelToken) -> Vec<Option<Outcome>> {
        let mut outcomes: Vec<Option<Outcome>> = items.iter().map(|_| None).collect();
        let mut batch = Vec::new();
        let mut folders = Vec::new();
        for (index, item) in items.iter().enumerate() {
            match lane(item) {
                Lane::Parallel => batch.push(index),
                Lane::Folder => folders.push(index),
                Lane::InOrder => {
                    self.run_batch(items, &batch, mode, cancel, &mut outcomes);
                    batch.clear();
                    if cancel.is_cancelled() {
                        return outcomes;
                    }
                    outcomes[index] = Some(self.run_item(item, mode, &mut HashSet::new()));
                }
            }
        }
        self.run_batch(items, &batch, mode, cancel, &mut outcomes);
        // Stable sort: plan order inside each depth.
        folders.sort_by_key(|&index| std::cmp::Reverse(depth(&items[index])));
        for level in folders.chunk_by(|&a, &b| depth(&items[a]) == depth(&items[b])) {
            self.run_batch(items, level, mode, cancel, &mut outcomes);
        }
        outcomes
    }

    /// Runs the path items at `indexes` (deletions of files, links or folders) in parallel.
    ///
    /// Items are grouped by folder: the links check runs once per folder, and a folder with
    /// several items is listed once to re-validate them (the listing reports each entry
    /// itself, as `symlink_metadata` would, without opening every file).
    fn run_batch(
        &self,
        items: &[Item],
        indexes: &[usize],
        mode: Mode,
        cancel: &CancelToken,
        outcomes: &mut [Option<Outcome>],
    ) {
        let mut groups: Vec<(&Path, Vec<usize>)> = Vec::new();
        let mut by_parent: HashMap<&Path, usize> = HashMap::new();
        for &index in indexes {
            let Target::Path { path } = &items[index].target else {
                continue;
            };
            let parent = path.parent().unwrap_or(path);
            let group = *by_parent.entry(parent).or_insert_with(|| {
                groups.push((parent, Vec::new()));
                groups.len() - 1
            });
            groups[group].1.push(index);
        }
        let done: Vec<(usize, Outcome)> = groups
            .par_iter()
            .map_init(HashSet::new, |safe_folders, (parent, group)| {
                self.run_group(items, parent, group, mode, cancel, safe_folders)
            })
            .flatten()
            .collect();
        for (index, outcome) in done {
            outcomes[index] = Some(outcome);
        }
    }

    /// Runs the items of one folder.
    fn run_group(
        &self,
        items: &[Item],
        parent: &Path,
        group: &[usize],
        mode: Mode,
        cancel: &CancelToken,
        safe_folders: &mut HashSet<PathBuf>,
    ) -> Vec<(usize, Outcome)> {
        if cancel.is_cancelled() {
            return Vec::new();
        }
        let path_of = |index: usize| match &items[index].target {
            Target::Path { path } => Some(path.as_path()),
            _ => None,
        };
        // Every item of the group has the same ancestors.
        let linked = group
            .first()
            .and_then(|&index| path_of(index))
            .is_some_and(|path| has_linked_ancestor(path, safe_folders));
        let listing = if !linked && group.len() > 1 {
            list_folder(parent)
        } else {
            HashMap::new()
        };
        group
            .par_iter()
            .filter_map(|&index| {
                if cancel.is_cancelled() {
                    return None;
                }
                let item = &items[index];
                if let Some(reason) = refusal(self.protected, &item.target) {
                    return Some((index, Outcome::Refused(reason)));
                }
                if linked {
                    return Some((index, Outcome::Skipped(SkipReason::LinkedPath)));
                }
                let path = path_of(index)?;
                let listed = path.file_name().and_then(|name| listing.get(name));
                let metadata = match listed {
                    Some(metadata) => Ok(metadata.clone()),
                    // Not listed (gone, or spelled differently): ask for this entry.
                    None => fs::symlink_metadata(path),
                };
                Some((
                    index,
                    act_on_path(path, item, mode, &self.keep, &self.links, metadata),
                ))
            })
            .collect()
    }

    fn run_item(&self, item: &Item, mode: Mode, safe_folders: &mut HashSet<PathBuf>) -> Outcome {
        if let Some(reason) = refusal(self.protected, &item.target) {
            return Outcome::Refused(reason);
        }
        match &item.target {
            Target::Registry { key, value } => self.run_registry(key, value.as_deref(), mode),
            Target::Path { path } => {
                run_path(path, item, mode, &self.keep, &self.links, safe_folders)
            }
            Target::Native { command } => self.run_native(item, command, mode),
        }
    }

    fn run_native(&self, item: &Item, command: &str, mode: Mode) -> Outcome {
        let unavailable = || {
            Outcome::Skipped(SkipReason::Unavailable {
                command: command.to_owned(),
            })
        };
        let (Some(ops), Some(native)) = (self.native, NativeCommand::from_command(command)) else {
            return unavailable();
        };
        if item.kind != ItemKind::Native {
            return Outcome::Skipped(SkipReason::Changed);
        }
        let run = match mode {
            Mode::DryRun => NativeRun {
                freed: None,
                ..ops.preview(native)
            },
            Mode::Execute => match ops.run(native) {
                Ok(run) => run,
                Err(error) => {
                    return Outcome::Failed(FailReason::Io {
                        message: error.to_string(),
                    });
                }
            },
        };
        Outcome::Native {
            acted: run.acted,
            freed: run.freed.unwrap_or(item.bytes),
            skipped: run.skipped,
        }
    }

    fn run_registry(&self, key: &str, value: Option<&str>, mode: Mode) -> Outcome {
        let Ok(key) = RegKeyPath::parse(key) else {
            return Outcome::Refused(format!("unsupported registry key `{key}`"));
        };
        let exists = match value {
            Some(name) => self.registry.value_exists(&key, name),
            None => self.registry.key_exists(&key),
        };
        if !exists {
            return Outcome::Skipped(SkipReason::Gone);
        }
        if mode == Mode::DryRun {
            return Outcome::Done { freed: 0 };
        }
        let deleted = match value {
            Some(name) => self.registry.delete_value(&key, name),
            None => self.registry.delete_key(&key),
        };
        match deleted {
            Ok(()) => Outcome::Done { freed: 0 },
            Err(error) => io_outcome(&error),
        }
    }
}

/// Groups options that must run one after another, keeping plan order: the native-only
/// options of one source share a group; every other option is alone.
fn lanes(options: &[PlannedOption]) -> Vec<Vec<&PlannedOption>> {
    let native_only = |planned: &PlannedOption| {
        !planned.items.is_empty()
            && planned
                .items
                .iter()
                .all(|item| item.kind == ItemKind::Native)
    };
    let mut lanes: Vec<Vec<&PlannedOption>> = Vec::new();
    let mut native: HashMap<&CleanerId, usize> = HashMap::new();
    for planned in options {
        if native_only(planned) {
            if let Some(&index) = native.get(&planned.cleaner) {
                lanes[index].push(planned);
                continue;
            }
            native.insert(&planned.cleaner, lanes.len());
        }
        lanes.push(vec![planned]);
    }
    lanes
}

/// How an item is scheduled within its option.
enum Lane {
    /// A file or link to delete: independent of every other item.
    Parallel,
    /// A folder to delete: after everything else, deepest first.
    Folder,
    /// Edits, row cleaners, registry and native items: alone, in plan order.
    InOrder,
}

fn lane(item: &Item) -> Lane {
    match (&item.operation, &item.target, item.kind) {
        (Operation::Delete, Target::Path { .. }, ItemKind::File | ItemKind::Link) => Lane::Parallel,
        (Operation::Delete, Target::Path { .. }, ItemKind::Dir) => Lane::Folder,
        _ => Lane::InOrder,
    }
}

/// Number of path components of a path item (0 for anything else).
fn depth(item: &Item) -> usize {
    match &item.target {
        Target::Path { path } => path.components().count(),
        _ => 0,
    }
}

fn send(events: Option<&Sender<FlushEvent>>, event: FlushEvent) {
    if let Some(events) = events {
        // A receiver that went away only means nobody is watching.
        let _ = events.send(event);
    }
}

fn run_path(
    path: &Path,
    item: &Item,
    mode: Mode,
    keep: &Result<KeepList, String>,
    links: &LinkTally,
    safe_folders: &mut HashSet<PathBuf>,
) -> Outcome {
    if has_linked_ancestor(path, safe_folders) {
        return Outcome::Skipped(SkipReason::LinkedPath);
    }
    act_on_path(path, item, mode, keep, links, fs::symlink_metadata(path))
}

/// Acts on a path item whose ancestors were checked, given its current metadata.
fn act_on_path(
    path: &Path,
    item: &Item,
    mode: Mode,
    keep: &Result<KeepList, String>,
    links: &LinkTally,
    metadata: io::Result<Metadata>,
) -> Outcome {
    let metadata = match metadata {
        Ok(metadata) => metadata,
        Err(error) => return io_outcome(&error),
    };
    if kind_of(&metadata) != item.kind {
        return Outcome::Skipped(SkipReason::Changed);
    }
    match (&item.operation, item.kind) {
        (Operation::Delete, ItemKind::File) => {
            let size = metadata.len();
            // A file with other hard links frees its bytes only when its last link goes.
            let shared = crate::os::links::identity(path)
                .ok()
                .filter(|file| file.links > 1);
            if mode == Mode::DryRun {
                // Every link is still there, so the count read is the real one: the dry run
                // tallies the links it would delete as the flush does.
                let freed = match shared {
                    Some(file) if !links.delete(file) => 0,
                    _ => size,
                };
                return Outcome::Done { freed };
            }
            if let Some(file) = shared {
                links.meet(file);
            }
            match remove_file(path, &metadata) {
                Ok(()) => Outcome::Done {
                    freed: match shared {
                        Some(file) if !links.delete(file) => 0,
                        _ => size,
                    },
                },
                Err(error) => io_outcome(&error),
            }
        }
        (Operation::Delete, ItemKind::Link) => dry_or(mode, || remove_link(path, &metadata)),
        (Operation::Delete, ItemKind::Dir) => dry_or(mode, || fs::remove_dir(path)),
        (Operation::Modify { command }, ItemKind::File) if command == "cookie" => {
            cookies(path, &metadata, keep, mode)
        }
        (Operation::Modify { command }, ItemKind::File) if command == "sqlite.vacuum" => {
            vacuum(path, mode)
        }
        (Operation::Modify { command }, ItemKind::File)
            if app_data::RowCleaner::from_command(command).is_some() =>
        {
            match app_data::RowCleaner::from_command(command) {
                Some(cleaner) => {
                    edit_outcome(app_data::clean_rows(path, cleaner, mode == Mode::DryRun))
                }
                None => Outcome::Skipped(SkipReason::Unavailable {
                    command: command.clone(),
                }),
            }
        }
        (Operation::Modify { command }, _) => Outcome::Skipped(SkipReason::Unavailable {
            command: command.clone(),
        }),
        (Operation::Edit(edit), ItemKind::File) => {
            edit_outcome(app_data::edit_file(path, edit, mode == Mode::DryRun))
        }
        (
            Operation::Edit(_),
            ItemKind::Dir
            | ItemKind::Link
            | ItemKind::RegistryKey
            | ItemKind::RegistryValue
            | ItemKind::Native,
        )
        | (Operation::Delete, ItemKind::RegistryKey | ItemKind::RegistryValue | ItemKind::Native) => {
            Outcome::Skipped(SkipReason::Changed)
        }
    }
}

fn edit_outcome(result: Result<u64, app_data::EditError>) -> Outcome {
    match result {
        Ok(freed) => Outcome::Done { freed },
        Err(app_data::EditError::Unrecognized) => Outcome::Skipped(SkipReason::Unrecognized),
        Err(app_data::EditError::Busy) => Outcome::Skipped(SkipReason::InUse),
        Err(app_data::EditError::Io(error)) => io_outcome(&error),
        Err(app_data::EditError::Sqlite(message)) => Outcome::Failed(FailReason::Io { message }),
    }
}

fn dry_or(mode: Mode, act: impl FnOnce() -> io::Result<()>) -> Outcome {
    if mode == Mode::DryRun {
        return Outcome::Done { freed: 0 };
    }
    match act() {
        Ok(()) => Outcome::Done { freed: 0 },
        Err(error) => io_outcome(&error),
    }
}

fn cookies(
    path: &Path,
    metadata: &Metadata,
    keep: &Result<KeepList, String>,
    mode: Mode,
) -> Outcome {
    let keep = match keep {
        Ok(keep) => keep,
        Err(message) => {
            return Outcome::Failed(FailReason::KeepListUnreadable {
                message: message.clone(),
            });
        }
    };
    if keep.is_empty() {
        return delete_cookie_files(path, metadata, mode);
    }
    match cookie::clean(path, keep, mode == Mode::DryRun) {
        Ok(freed) => Outcome::Done { freed },
        Err(CookieError::NotCookieDatabase) => Outcome::Skipped(SkipReason::NotCookieDatabase),
        Err(CookieError::Busy) => Outcome::Skipped(SkipReason::InUse),
        Err(CookieError::Io(error)) => io_outcome(&error),
        Err(CookieError::Sqlite(message)) => Outcome::Failed(FailReason::Io { message }),
    }
}

/// Nothing is kept: the database goes whole, with its `-wal` and `-shm` files.
fn delete_cookie_files(path: &Path, metadata: &Metadata, mode: Mode) -> Outcome {
    let side: Vec<(PathBuf, Metadata)> = cookie::side_files(path)
        .filter_map(|side| fs::symlink_metadata(&side).ok().map(|m| (side, m)))
        .filter(|(_, m)| m.is_file())
        .collect();
    let mut freed = metadata.len();
    if mode == Mode::DryRun {
        return Outcome::Done {
            freed: side
                .iter()
                .fold(freed, |sum, (_, m)| sum.saturating_add(m.len())),
        };
    }
    if let Err(error) = remove_file(path, metadata) {
        return io_outcome(&error);
    }
    for (side, side_metadata) in side {
        // The database is gone; a side file that cannot go is left for SQLite to discard.
        if remove_file(&side, &side_metadata).is_ok() {
            freed = freed.saturating_add(side_metadata.len());
        }
    }
    Outcome::Done { freed }
}

fn vacuum(path: &Path, mode: Mode) -> Outcome {
    if mode == Mode::DryRun {
        return match sqlite::is_sqlite(path) {
            Ok(true) => Outcome::Done { freed: 0 },
            Ok(false) => Outcome::Skipped(SkipReason::NotSqlite),
            Err(error) => io_outcome(&error),
        };
    }
    match sqlite::vacuum(path) {
        Ok(freed) => Outcome::Done { freed },
        Err(VacuumError::NotSqlite) => Outcome::Skipped(SkipReason::NotSqlite),
        Err(VacuumError::Busy) => Outcome::Skipped(SkipReason::InUse),
        Err(VacuumError::Io(error)) => io_outcome(&error),
        Err(VacuumError::Sqlite(message)) => Outcome::Failed(FailReason::Io { message }),
    }
}

/// Whether any folder between the drive root and `path` is a link or junction.
/// Folders found to be plain are remembered for the rest of the option.
fn has_linked_ancestor(path: &Path, safe_folders: &mut HashSet<PathBuf>) -> bool {
    for ancestor in path.ancestors().skip(1) {
        if ancestor.parent().is_none() || ancestor.as_os_str().is_empty() {
            break;
        }
        if safe_folders.contains(ancestor) {
            break;
        }
        match fs::symlink_metadata(ancestor) {
            Ok(metadata) if metadata.file_type().is_symlink() => return true,
            Ok(_) => {
                safe_folders.insert(ancestor.to_path_buf());
            }
            // A missing folder means the item is gone; the item check reports it.
            Err(_) => return false,
        }
    }
    false
}

/// The entries of `folder` by exact name, with the metadata the listing reports for each
/// entry itself (links are not followed). Empty when the folder cannot be listed: each item
/// then asks for its own metadata.
fn list_folder(folder: &Path) -> HashMap<OsString, Metadata> {
    let Ok(entries) = fs::read_dir(folder) else {
        return HashMap::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            Some((entry.file_name(), metadata))
        })
        .collect()
}

fn kind_of(metadata: &Metadata) -> ItemKind {
    let kind = metadata.file_type();
    if kind.is_symlink() {
        ItemKind::Link
    } else if kind.is_dir() {
        ItemKind::Dir
    } else {
        ItemKind::File
    }
}

fn remove_file(path: &Path, metadata: &Metadata) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error)
            if error.kind() == io::ErrorKind::PermissionDenied
                && metadata.permissions().readonly() =>
        {
            let mut permissions = metadata.permissions();
            #[allow(
                clippy::permissions_set_readonly_false,
                reason = "on Windows this only clears the read-only attribute of a file we delete"
            )]
            permissions.set_readonly(false);
            fs::set_permissions(path, permissions)?;
            fs::remove_file(path)
        }
        other => other,
    }
}

/// Removes the link itself, never what it points to.
fn remove_link(path: &Path, metadata: &Metadata) -> io::Result<()> {
    if is_directory_link(metadata) {
        fs::remove_dir(path)
    } else {
        fs::remove_file(path)
    }
}

#[cfg(windows)]
fn is_directory_link(metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    metadata.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0
}

#[cfg(not(windows))]
fn is_directory_link(_metadata: &Metadata) -> bool {
    false
}

fn io_outcome(error: &io::Error) -> Outcome {
    // ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION.
    if matches!(error.raw_os_error(), Some(32 | 33)) {
        return Outcome::Skipped(SkipReason::InUse);
    }
    match error.kind() {
        io::ErrorKind::NotFound => Outcome::Skipped(SkipReason::Gone),
        io::ErrorKind::DirectoryNotEmpty => Outcome::Skipped(SkipReason::NotEmpty),
        io::ErrorKind::PermissionDenied => Outcome::Failed(FailReason::AccessDenied),
        _ => Outcome::Failed(FailReason::Io {
            message: error.to_string(),
        }),
    }
}
