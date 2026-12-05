//! File-system searches. Read-only; links are never followed.

use std::fs::Metadata;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::iter::{IntoParallelIterator, ParallelIterator};

use crate::model::{CancelToken, ItemKind};

/// An entry a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) path: PathBuf,
    pub(crate) kind: ItemKind,
    pub(crate) bytes: u64,
}

impl Found {
    fn from_metadata(path: PathBuf, metadata: &Metadata) -> Self {
        let file_type = metadata.file_type();
        let (kind, bytes) = if file_type.is_symlink() {
            (ItemKind::Link, 0)
        } else if file_type.is_dir() {
            (ItemKind::Dir, 0)
        } else {
            (ItemKind::File, metadata.len())
        };
        Self { path, kind, bytes }
    }
}

/// Which entries a walk yields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Walk {
    /// Files below the folder.
    Files,
    /// Files and folders below the folder.
    All,
    /// Files and folders below the folder, then the folder itself.
    Top,
}

/// Runs searches, collecting problems as `(path, message)` and stopping on cancellation.
#[derive(Debug)]
pub(crate) struct Searcher<'a> {
    cancel: &'a CancelToken,
    pub(crate) problems: Vec<(String, String)>,
}

pub(crate) const GLOB_OPTIONS: glob::MatchOptions = glob::MatchOptions {
    case_sensitive: false,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

impl<'a> Searcher<'a> {
    pub(crate) fn new(cancel: &'a CancelToken) -> Self {
        Self {
            cancel,
            problems: Vec::new(),
        }
    }

    fn problem(&mut self, path: &Path, error: &dyn std::fmt::Display) {
        self.problems
            .push((path.display().to_string(), error.to_string()));
    }

    /// `search="file"`: the path itself, when it exists.
    pub(crate) fn file(&mut self, path: &Path, emit: &mut dyn FnMut(Found)) {
        match std::fs::symlink_metadata(path) {
            Ok(metadata) => emit(Found::from_metadata(path.to_path_buf(), &metadata)),
            Err(error) if is_missing(&error) => {}
            Err(error) => self.problem(path, &error),
        }
    }

    /// `search="glob"`: every existing path matching the pattern.
    pub(crate) fn glob(&mut self, pattern: &str, emit: &mut dyn FnMut(Found)) {
        let matches = match glob::glob_with(pattern, GLOB_OPTIONS) {
            Ok(matches) => matches,
            Err(error) => {
                self.problem(Path::new(pattern), &error);
                return;
            }
        };
        for entry in matches {
            if self.cancel.is_cancelled() {
                return;
            }
            match entry {
                Ok(path) => self.file(&path, emit),
                Err(error) if is_missing(error.error()) => {}
                Err(error) => {
                    let path = error.path().to_path_buf();
                    self.problem(&path, error.error());
                }
            }
        }
    }

    /// `search="walk.*"`: walks every folder the pattern matches.
    pub(crate) fn walk(&mut self, pattern: &str, walk: Walk, emit: &mut dyn FnMut(Found)) {
        let mut roots = Vec::new();
        self.glob(pattern, &mut |found| roots.push(found));
        for root in roots {
            if self.cancel.is_cancelled() {
                return;
            }
            if root.kind == ItemKind::Dir {
                self.walk_below(&root.path, walk == Walk::Files, emit);
            }
            if walk == Walk::Top {
                emit(root);
            }
        }
    }

    /// `search="deep"`: files below the deep roots, from the listing shared by every deep
    /// action of the scan. Problems met during that walk go to the first caller only.
    pub(crate) fn deep(&mut self, listing: &DeepListing, emit: &mut dyn FnMut(Found)) {
        if self.cancel.is_cancelled() {
            return;
        }
        if !listing.reported.swap(true, Ordering::Relaxed) {
            self.problems
                .extend(listing.listing.problems.iter().cloned());
        }
        for found in &listing.listing.found {
            if self.cancel.is_cancelled() {
                return;
            }
            emit(found.clone());
        }
    }

    /// Everything below `root` (not `root` itself), folders after their contents.
    fn walk_below(&mut self, root: &Path, files_only: bool, emit: &mut dyn FnMut(Found)) {
        let listing = list_below(root, files_only, self.cancel);
        if self.cancel.is_cancelled() {
            return;
        }
        self.problems.extend(listing.problems);
        for found in listing.found {
            emit(found);
        }
    }
}

/// The files below the deep roots, listed once per scan and shared by every `search="deep"`
/// action (BleachBit's `DeepScan` also walks each root once for all searches).
#[derive(Debug, Default)]
pub(crate) struct DeepListing {
    listing: Listing,
    reported: AtomicBool,
}

impl DeepListing {
    /// Lists the files below each root; empty when cancelled.
    pub(crate) fn walk(roots: &[PathBuf], cancel: &CancelToken) -> Self {
        let mut listing = Listing::default();
        for root in roots {
            if cancel.is_cancelled() {
                return Self::default();
            }
            let below = list_below(root, true, cancel);
            listing.found.extend(below.found);
            listing.problems.extend(below.problems);
        }
        Self {
            listing,
            reported: AtomicBool::new(false),
        }
    }
}

/// Entries and problems found below one folder.
#[derive(Debug, Default)]
struct Listing {
    found: Vec<Found>,
    problems: Vec<(String, String)>,
}

/// Lists everything below `dir`, walking sub-folders in parallel. Links are
/// listed but never descended (on Windows, junctions report as links too).
fn list_below(dir: &Path, files_only: bool, cancel: &CancelToken) -> Listing {
    let mut listing = Listing::default();
    let mut problem = |path: &Path, error: &io::Error| {
        if !is_missing(error) {
            listing
                .problems
                .push((path.display().to_string(), error.to_string()));
        }
    };
    let mut subdirs = Vec::new();
    let mut files = Vec::new();
    match std::fs::read_dir(dir) {
        Ok(entries) => {
            for entry in entries {
                if cancel.is_cancelled() {
                    return Listing::default();
                }
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) => {
                        problem(dir, &error);
                        continue;
                    }
                };
                let path = entry.path();
                // On Windows the entry metadata comes from the directory listing
                // and describes the entry itself, not a link target.
                match entry.metadata() {
                    Ok(metadata) => {
                        let found = Found::from_metadata(path, &metadata);
                        if found.kind == ItemKind::Dir {
                            subdirs.push(found);
                        } else {
                            files.push(found);
                        }
                    }
                    Err(error) => problem(&path, &error),
                }
            }
        }
        Err(error) => problem(dir, &error),
    }
    listing.found = files;
    let children: Vec<Listing> = subdirs
        .into_par_iter()
        .map(|sub| {
            let mut child = list_below(&sub.path, files_only, cancel);
            if !files_only {
                child.found.push(sub);
            }
            child
        })
        .collect();
    for child in children {
        listing.found.extend(child.found);
        listing.problems.extend(child.problems);
    }
    listing
}

fn is_missing(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{DeepListing, Found, Searcher, Walk};
    use crate::model::{CancelToken, ItemKind};

    fn names(root: &Path, found: &[Found]) -> Vec<String> {
        found
            .iter()
            .map(|f| {
                f.path.strip_prefix(root).map_or_else(
                    |_| f.path.display().to_string(),
                    |p| p.display().to_string(),
                )
            })
            .collect()
    }

    fn tree() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let t = dir.path().join("T");
        fs::create_dir_all(t.join("sub")).unwrap();
        fs::write(t.join("a.txt"), b"0123456789").unwrap();
        fs::write(t.join("sub").join("b.txt"), b"01234567890123456789").unwrap();
        dir
    }

    fn collect(run: impl FnOnce(&mut Searcher<'_>, &mut dyn FnMut(Found))) -> (Vec<Found>, usize) {
        let cancel = CancelToken::new();
        let mut searcher = Searcher::new(&cancel);
        let mut found = Vec::new();
        run(&mut searcher, &mut |f| found.push(f));
        (found, searcher.problems.len())
    }

    #[test]
    fn file_search() {
        let dir = tree();
        let (found, problems) = collect(|s, emit| {
            s.file(&dir.path().join("T").join("a.txt"), emit);
            s.file(&dir.path().join("T").join("missing"), emit);
        });
        assert_eq!(problems, 0);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].kind, found[0].bytes), (ItemKind::File, 10));
    }

    #[test]
    fn glob_is_case_insensitive_and_includes_dotfiles() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.log", "B.LOG", "c.txt", ".d.log"] {
            fs::write(dir.path().join(name), b"x").unwrap();
        }
        let pattern = format!("{}\\*.log", dir.path().display());
        let (found, _) = collect(|s, emit| s.glob(&pattern, emit));
        let mut got = names(dir.path(), &found);
        got.sort();
        assert_eq!(got, [".d.log", "B.LOG", "a.log"]);
    }

    #[test]
    fn walk_all_yields_folders_after_contents_and_not_the_root() {
        let dir = tree();
        let root = dir.path().join("T");
        let pattern = root.display().to_string();
        let (found, _) = collect(|s, emit| s.walk(&pattern, Walk::All, emit));
        let got = names(&root, &found);
        assert_eq!(got.len(), 3);
        let sub = got.iter().position(|n| n == "sub").unwrap();
        let b = got.iter().position(|n| n == "sub\\b.txt").unwrap();
        assert!(b < sub);
        assert!(got.contains(&"a.txt".to_owned()));
    }

    #[test]
    fn walk_files_and_walk_top() {
        let dir = tree();
        let root = dir.path().join("T");
        let pattern = root.display().to_string();
        let (files, _) = collect(|s, emit| s.walk(&pattern, Walk::Files, emit));
        assert!(files.iter().all(|f| f.kind == ItemKind::File));
        assert_eq!(files.len(), 2);
        let (top, _) = collect(|s, emit| s.walk(&pattern, Walk::Top, emit));
        assert_eq!(top.len(), 4);
        assert_eq!(top.last().map(|f| f.path.clone()), Some(root));
    }

    #[test]
    fn deep_walks_only_supplied_roots() {
        let dir = tree();
        let cancel = CancelToken::new();
        let empty = DeepListing::walk(&[], &cancel);
        let (none, _) = collect(|s, emit| s.deep(&empty, emit));
        assert_eq!(none.len(), 0);
        let listing = DeepListing::walk(&[dir.path().to_path_buf()], &cancel);
        let (found, _) = collect(|s, emit| s.deep(&listing, emit));
        assert_eq!(found.len(), 2);
        // Every deep action reads the same listing.
        let (again, _) = collect(|s, emit| s.deep(&listing, emit));
        assert_eq!(again, found);
    }

    #[test]
    fn cancelled_search_stops() {
        let dir = tree();
        let cancel = CancelToken::new();
        cancel.cancel();
        let mut searcher = Searcher::new(&cancel);
        let mut count = 0;
        searcher.walk(
            &dir.path().join("T").display().to_string(),
            Walk::All,
            &mut |_| count += 1,
        );
        assert_eq!(count, 0);
    }
}
