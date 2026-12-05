//! Runs a deletion plan, re-validating every item right before acting on it.

use std::collections::{BTreeMap, HashSet};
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
use crate::native::NativeOps;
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
}

/// What happened to one item.
enum Outcome {
    Done { freed: u64 },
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
    /// Options run in parallel, items of an option in plan order. Cancellation
    /// stops at the next item; work already done is reported.
    pub fn execute(
        &self,
        plan: &DeletionPlan,
        running: &BTreeMap<CleanerId, String>,
        mode: Mode,
        events: Option<&Sender<FlushEvent>>,
        cancel: &CancelToken,
    ) -> FlushReport {
        let outcomes: Vec<OptionOutcome> = plan
            .options
            .par_iter()
            .map(|planned| self.run_option(planned, running, mode, events, cancel))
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
        let mut safe_folders = HashSet::new();
        for item in &planned.items {
            if cancel.is_cancelled() {
                break;
            }
            match self.run_item(item, mode, &mut safe_folders) {
                Outcome::Done { freed } => {
                    result.deleted += 1;
                    result.freed = ByteSize(result.freed.0.saturating_add(freed));
                }
                Outcome::Skipped(reason) => result.skipped.push(ItemNote {
                    target: item.target.clone(),
                    reason,
                }),
                Outcome::Failed(reason) => result.failed.push(ItemNote {
                    target: item.target.clone(),
                    reason,
                }),
                Outcome::Refused(reason) => refused.push(Refused {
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

    fn run_item(&self, item: &Item, mode: Mode, safe_folders: &mut HashSet<PathBuf>) -> Outcome {
        if let Some(reason) = refusal(self.protected, &item.target) {
            return Outcome::Refused(reason);
        }
        match &item.target {
            Target::Registry { key, value } => self.run_registry(key, value.as_deref(), mode),
            Target::Path { path } => run_path(path, item, mode, &self.keep, safe_folders),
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
        if mode == Mode::DryRun {
            return Outcome::Done { freed: item.bytes };
        }
        match ops.run(native) {
            Ok(()) => Outcome::Done { freed: item.bytes },
            Err(error) => Outcome::Failed(FailReason::Io {
                message: error.to_string(),
            }),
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
    safe_folders: &mut HashSet<PathBuf>,
) -> Outcome {
    if has_linked_ancestor(path, safe_folders) {
        return Outcome::Skipped(SkipReason::LinkedPath);
    }
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) => return io_outcome(&error),
    };
    if kind_of(&metadata) != item.kind {
        return Outcome::Skipped(SkipReason::Changed);
    }
    match (&item.operation, item.kind) {
        (Operation::Delete, ItemKind::File) => {
            let size = metadata.len();
            if mode == Mode::DryRun {
                return Outcome::Done { freed: size };
            }
            match remove_file(path, &metadata) {
                Ok(()) => Outcome::Done { freed: size },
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
