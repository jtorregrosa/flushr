//! Scan requests, results and progress events.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use flushr_core::rules::{CleanerId, OptionId};
use flushr_core::size::ByteSize;
use serde::Serialize;

use crate::search::{is_below, path_key};

/// What to scan.
#[derive(Debug, Clone, Default)]
pub struct ScanRequest {
    /// Which options to scan.
    pub selection: Selection,
    /// Folders `search="deep"` actions walk. Empty means deep actions yield nothing.
    pub deep_roots: Vec<PathBuf>,
    /// Where `flushr.project` actions look for projects.
    pub projects: ProjectRoots,
}

/// Where project artifacts are searched.
#[derive(Debug, Clone, Default)]
pub struct ProjectRoots {
    /// Folders searched, with everything below them. Empty means project actions yield
    /// nothing.
    pub roots: Vec<PathBuf>,
    /// Folders below the roots that are not searched (system and app data folders).
    pub skip: Vec<PathBuf>,
}

/// One project artifact folder an option found, measured on its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    /// The artifact folder (deleted with everything in it).
    pub path: PathBuf,
    /// The project it belongs to: the repository holding it, or else the folder with the
    /// project's marker.
    pub project: PathBuf,
    /// Files in it.
    pub files: u64,
    /// Bytes freed by deleting it.
    pub bytes: ByteSize,
    /// When the project last changed, in seconds since the Unix epoch, when known.
    pub last_activity: Option<u64>,
}

impl Artifact {
    /// Whether its project has not changed for more than `days` days as of `now`, in
    /// seconds since the Unix epoch. A project whose activity is unknown counts as active.
    #[must_use]
    pub fn idle(&self, days: u32, now: u64) -> bool {
        self.last_activity
            .is_some_and(|at| now.saturating_sub(at) > u64::from(days) * 86_400)
    }
}

/// A subset of the loaded options.
#[derive(Debug, Clone, Default)]
pub enum Selection {
    /// Every loaded option.
    #[default]
    All,
    /// Only these cleaners or options.
    Only(Vec<OptionRef>),
}

/// A whole cleaner, or one of its options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionRef {
    /// Cleaner id.
    pub cleaner: CleanerId,
    /// Option id, or `None` for every option of the cleaner.
    pub option: Option<OptionId>,
}

impl Selection {
    /// Whether the option is part of the selection.
    #[must_use]
    pub fn includes(&self, cleaner: &CleanerId, option: &OptionId) -> bool {
        match self {
            Self::All => true,
            Self::Only(refs) => refs.iter().any(|selected| {
                &selected.cleaner == cleaner && selected.option.as_ref().is_none_or(|o| o == option)
            }),
        }
    }
}

/// The result of a scan.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    /// Scanned options in rule order (cleaner id, then option order).
    pub options: Vec<OptionScan>,
    /// Problems met while scanning; the scan continued past each of them.
    pub issues: Vec<ScanIssue>,
    /// Whether the scan was cancelled before finishing. Only finished options are listed.
    pub cancelled: bool,
    /// Hard-linked files whose links are all among the items but held by several holders,
    /// grouped by holder set. No option counts them; they are freed when every holder is.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<SharedLinks>,
}

/// Hard-linked files whose links are held by the same several holders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedLinks {
    /// Who holds their links, sorted: deleting them all frees the files.
    pub holders: Vec<Holder>,
    /// How many files.
    pub files: u64,
    /// Their bytes, each file once.
    pub bytes: ByteSize,
}

/// What holds links of a hard-linked file: an option, and for a project option the artifact.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Holder {
    /// Cleaner id.
    pub cleaner: CleanerId,
    /// Option id.
    pub option: OptionId,
    /// The project artifact holding the links, for a project option.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact: Option<PathBuf>,
}

impl ScanReport {
    /// Reclaimable bytes over every listed option, each byte once: a project artifact
    /// inside another one (`target\debug\incremental` inside `target`) is not added again.
    #[must_use]
    pub fn total_bytes(&self) -> ByteSize {
        let all: ByteSize = self.options.iter().map(|option| option.bytes).sum();
        let nested: ByteSize = self.nested_artifacts().map(|artifact| artifact.bytes).sum();
        let shared: ByteSize = self.shared.iter().map(|group| group.bytes).sum();
        ByteSize(all.0.saturating_sub(nested.0).saturating_add(shared.0))
    }

    /// The shared link groups whose holders all pass `on`: what a selection frees beyond
    /// its options' own bytes.
    pub fn reachable_shared(
        &self,
        mut on: impl FnMut(&Holder) -> bool,
    ) -> impl Iterator<Item = &SharedLinks> {
        self.shared
            .iter()
            .filter(move |group| group.holders.iter().all(&mut on))
    }

    /// Files over every listed option, each once, as [`Self::total_bytes`] counts bytes.
    #[must_use]
    pub fn total_files(&self) -> u64 {
        let all: u64 = self.options.iter().map(|option| option.files).sum();
        let nested: u64 = self.nested_artifacts().map(|artifact| artifact.files).sum();
        all.saturating_sub(nested)
    }

    /// Project artifacts that lie inside another listed artifact.
    pub fn nested_artifacts(&self) -> impl Iterator<Item = &Artifact> {
        let folders: Vec<String> = self
            .options
            .iter()
            .flat_map(|option| &option.artifacts)
            .map(|artifact| path_key(&artifact.path))
            .collect();
        self.options
            .iter()
            .flat_map(|option| &option.artifacts)
            .filter(move |artifact| {
                let key = path_key(&artifact.path);
                folders.iter().any(|folder| is_below(&key, folder))
            })
    }

    /// Cleaners for which at least one option found something: the sources the
    /// catalog treats as installed (`Catalog::visible`).
    #[must_use]
    pub fn present_cleaners(&self) -> BTreeSet<CleanerId> {
        self.options
            .iter()
            .filter(|option| !option.items.is_empty())
            .map(|option| option.cleaner.clone())
            .collect()
    }

    /// Keeps only the project artifacts `keep` accepts. The items inside the others leave
    /// the report too, so a plan built from it cannot reach them; files and bytes follow.
    /// Options without artifacts are left as they are.
    pub fn retain_artifacts(&mut self, mut keep: impl FnMut(&Artifact) -> bool) {
        for option in &mut self.options {
            if option.artifacts.is_empty() {
                continue;
            }
            option.artifacts.retain(|artifact| keep(artifact));
            let kept: HashSet<&Path> = option
                .artifacts
                .iter()
                .map(|artifact| artifact.path.as_path())
                .collect();
            option.items.retain(|item| match &item.target {
                Target::Path { path } => path.ancestors().any(|folder| kept.contains(folder)),
                _ => false,
            });
            option.files = option.artifacts.iter().map(|artifact| artifact.files).sum();
            option.bytes = option.artifacts.iter().map(|artifact| artifact.bytes).sum();
        }
        // A group that names a dropped artifact can no longer be reached.
        let kept: HashSet<(&CleanerId, &OptionId, &Path)> =
            self.options
                .iter()
                .flat_map(|option| {
                    option.artifacts.iter().map(move |artifact| {
                        (&option.cleaner, &option.option, artifact.path.as_path())
                    })
                })
                .collect();
        self.shared.retain(|group| {
            group.holders.iter().all(|holder| {
                holder
                    .artifact
                    .as_deref()
                    .is_none_or(|path| kept.contains(&(&holder.cleaner, &holder.option, path)))
            })
        });
    }
}

/// What one option would affect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionScan {
    /// Cleaner id.
    pub cleaner: CleanerId,
    /// Option id.
    pub option: OptionId,
    /// Whether flushr can act on this option.
    pub status: OptionStatus,
    /// Affected entries, deduplicated, in discovery order.
    pub items: Vec<Item>,
    /// Number of items that are files.
    pub files: u64,
    /// Bytes freed by deleting the files.
    pub bytes: ByteSize,
    /// The project artifact folders the items belong to, for `flushr.project` options.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub artifacts: Vec<Artifact>,
}

/// Whether flushr can act on an option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OptionStatus {
    /// Every action is supported; the items are complete.
    Complete,
    /// The option uses commands flushr does not run yet; it lists no items.
    Unsupported {
        /// The unsupported commands.
        commands: Vec<String>,
    },
}

/// One affected file, folder, link or registry entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Where it is.
    pub target: Target,
    /// What it is.
    pub kind: ItemKind,
    /// Logical size (files only; zero otherwise).
    pub bytes: u64,
    /// What would be done to it.
    pub operation: Operation,
}

/// Location of an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Target {
    /// A file-system path.
    Path {
        /// The path.
        path: PathBuf,
    },
    /// A registry key, or one value of it.
    Registry {
        /// Key path, e.g. `HKCU\Software\Foo`.
        key: String,
        /// Value name, when the item is a value.
        value: Option<String>,
    },
    /// A Windows facility cleaned through a native call (Recycle Bin, DNS cache, clipboard).
    Native {
        /// The native command, e.g. `flushr.recycle_bin`.
        command: String,
    },
}

/// The type of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemKind {
    /// A regular file.
    File,
    /// A folder.
    Dir,
    /// A symbolic link or junction (never followed).
    Link,
    /// A registry key.
    RegistryKey,
    /// A registry value.
    RegistryValue,
    /// A Windows facility cleaned through a native call; its bytes count as reclaimable.
    Native,
}

/// What an action would do to an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Operation {
    /// Remove it.
    Delete,
    /// Change it in place, e.g. vacuum a database.
    Modify {
        /// The CleanerML command, e.g. `sqlite.vacuum`.
        command: String,
    },
    /// Edit an application data file in place, removing only what the action names.
    Edit(Edit),
}

/// An in-place edit of an application data file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "edit", rename_all = "camelCase")]
pub enum Edit {
    /// Remove the JSON keys at `address` (`/`-separated, `*` matches every key).
    Json {
        /// Key path inside the document.
        address: String,
    },
    /// Remove an INI section, or one parameter of it.
    Ini {
        /// Section name, matched exactly.
        section: String,
        /// Parameter to remove; the whole section when absent.
        parameter: Option<String>,
    },
    /// Remove the history entries of a LibreOffice/OpenOffice `registrymodifications.xcu`.
    OfficeRegistryModifications,
}

impl Edit {
    /// The CleanerML command behind this edit.
    #[must_use]
    pub fn command(&self) -> &'static str {
        match self {
            Self::Json { .. } => "json",
            Self::Ini { .. } => "ini",
            Self::OfficeRegistryModifications => "office_registrymodifications",
        }
    }
}

impl Operation {
    /// The CleanerML command behind a modify or edit operation.
    #[must_use]
    pub fn command(&self) -> Option<&str> {
        match self {
            Self::Delete => None,
            Self::Modify { command } => Some(command),
            Self::Edit(edit) => Some(edit.command()),
        }
    }
}

/// A problem met while scanning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanIssue {
    /// Cleaner being scanned.
    pub cleaner: CleanerId,
    /// Option being scanned, when the problem belongs to one.
    pub option: Option<OptionId>,
    /// The path or registry key involved, as far as it was resolved.
    pub path: String,
    /// What went wrong.
    pub message: String,
}

/// Progress of a running scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum ScanEvent {
    /// An option started scanning.
    OptionStarted {
        /// Cleaner id.
        cleaner: CleanerId,
        /// Option id.
        option: OptionId,
    },
    /// Counts so far of an option still scanning (at most one per option every 100 ms).
    OptionProgress {
        /// Cleaner id.
        cleaner: CleanerId,
        /// Option id.
        option: OptionId,
        /// Files found so far.
        files: u64,
        /// Reclaimable bytes found so far.
        bytes: ByteSize,
    },
    /// An option finished scanning.
    OptionFinished {
        /// Cleaner id.
        cleaner: CleanerId,
        /// Option id.
        option: OptionId,
        /// Files found.
        files: u64,
        /// Reclaimable bytes.
        bytes: ByteSize,
    },
    /// The scan started indexing a volume. Options that walk no folder may already be running.
    VolumeIndexing {
        /// Drive, such as `C:`.
        volume: String,
    },
    /// A volume the scan walks was indexed, or is walked folder by folder instead. Sent before
    /// any option that walks folders starts.
    VolumeIndexed {
        /// Drive, such as `C:`.
        volume: String,
        /// Time spent on the volume, in milliseconds.
        millis: u64,
        /// Names in the index, when it was built.
        entries: Option<u64>,
        /// File records that could not be read (their entries are missing from the index).
        unreadable: u64,
        /// Why the volume is walked instead, when it was not indexed.
        walked_because: Option<String>,
    },
    /// The scan ended; always the last event.
    Finished {
        /// Whether it was cancelled.
        cancelled: bool,
    },
}

/// Requests cancellation of a running scan. Clones share the same flag.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// A token that has not been cancelled.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Requests cancellation.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether cancellation was requested.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use flushr_core::rules::{CleanerId, OptionId};
    use flushr_core::size::ByteSize;

    use super::{Artifact, Holder, OptionScan, OptionStatus, ScanReport, SharedLinks};

    fn holder(option: &str, artifact: Option<&str>) -> Holder {
        Holder {
            cleaner: CleanerId::new("c"),
            option: OptionId::new(option),
            artifact: artifact.map(PathBuf::from),
        }
    }

    fn report() -> ScanReport {
        let artifact = |path: &str, idle: bool| Artifact {
            path: PathBuf::from(path),
            project: PathBuf::from(path),
            files: 1,
            bytes: ByteSize(10),
            last_activity: Some(u64::from(idle)),
        };
        let option = |id: &str, artifacts: Vec<Artifact>| OptionScan {
            cleaner: CleanerId::new("c"),
            option: OptionId::new(id),
            status: OptionStatus::Complete,
            items: Vec::new(),
            files: 2,
            bytes: ByteSize(20),
            artifacts,
        };
        let group = |holders: Vec<Holder>, bytes: u64| SharedLinks {
            holders,
            files: 1,
            bytes: ByteSize(bytes),
        };
        ScanReport {
            options: vec![
                option("store", Vec::new()),
                option("modules", vec![artifact("p", true), artifact("q", false)]),
            ],
            shared: vec![
                group(
                    vec![holder("modules", Some("p")), holder("store", None)],
                    100,
                ),
                group(
                    vec![holder("modules", Some("q")), holder("store", None)],
                    1000,
                ),
            ],
            ..ScanReport::default()
        }
    }

    #[test]
    fn totals_add_shared_links_and_selections_reach_their_groups() {
        let report = report();
        assert_eq!(report.total_bytes().0, 20 + 20 + 100 + 1000);
        let reached: Vec<u64> = report
            .reachable_shared(|holder| holder.artifact.as_deref() != Some("q".as_ref()))
            .map(|group| group.bytes.0)
            .collect();
        assert_eq!(reached, [100]);
    }

    #[test]
    fn retained_artifacts_keep_only_their_groups() {
        let mut report = report();
        report.retain_artifacts(|artifact| artifact.last_activity == Some(1));
        assert_eq!(report.shared.len(), 1);
        assert_eq!(report.shared[0].bytes.0, 100);
    }
}
