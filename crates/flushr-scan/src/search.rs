//! File-system searches. Read-only; links are never followed.

use std::collections::{HashMap, HashSet};
use std::fs::Metadata;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use rayon::iter::{IntoParallelIterator, ParallelIterator};

use crate::expand::normalize;
use crate::index::Indexes;
use crate::model::{CancelToken, ItemKind};

/// An entry a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) path: PathBuf,
    pub(crate) kind: ItemKind,
    pub(crate) bytes: u64,
    /// For a file with more than one hard link, which file it is and how many links it has.
    /// Known only from the NTFS index; `None` otherwise.
    pub(crate) hard_links: Option<HardLinks>,
}

/// One file with several hard links: its volume, its file record and its link count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct HardLinks {
    pub(crate) volume: char,
    pub(crate) record: u32,
    pub(crate) count: u16,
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
        Self {
            path,
            kind,
            bytes,
            hard_links: None,
        }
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
    /// Listings shared with the other walks of the scan.
    shared: Option<&'a SharedWalks>,
    /// NTFS indexes that list folders without walking them.
    index: Option<&'a Indexes>,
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
            shared: None,
            index: None,
            problems: Vec::new(),
        }
    }

    /// Lists folders from `index` when it can place them.
    pub(crate) fn indexed(mut self, index: Option<&'a Indexes>) -> Self {
        self.index = index;
        self
    }

    /// Walks claimed roots through `shared`, so each is listed once per scan.
    pub(crate) fn sharing(mut self, shared: &'a SharedWalks) -> Self {
        self.shared = Some(shared);
        self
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
                match self.shared {
                    Some(shared) if shared.claims.contains(&path_key(&root.path)) => {
                        self.walk_shared(shared, &root.path, walk == Walk::Files, emit);
                    }
                    _ => self.walk_below(&root.path, walk == Walk::Files, emit),
                }
            }
            if walk == Walk::Top {
                emit(root);
            }
        }
    }

    /// Walks the folder `root` itself (no pattern), as `walk` does for one matching folder.
    pub(crate) fn walk_dir(&mut self, root: &Path, walk: Walk, emit: &mut dyn FnMut(Found)) {
        let metadata = match std::fs::symlink_metadata(root) {
            Ok(metadata) => metadata,
            Err(error) if is_missing(&error) => return,
            Err(error) => {
                self.problem(root, &error);
                return;
            }
        };
        let found = Found::from_metadata(root.to_path_buf(), &metadata);
        if found.kind != ItemKind::Dir {
            return;
        }
        self.walk_below(root, walk == Walk::Files, emit);
        if walk == Walk::Top && !self.cancel.is_cancelled() {
            emit(found);
        }
    }

    /// `search="flushr.obsolete"`: the folders that `dir\.obsolete` (VS Code's list of
    /// extension versions it has given up) marks `true`, each with everything in it and the
    /// folder last. Only plain folder names directly inside `dir` count; a malformed list is a
    /// problem and yields nothing.
    pub(crate) fn obsolete(&mut self, dir: &Path, emit: &mut dyn FnMut(Found)) {
        let list = dir.join(OBSOLETE_LIST);
        let text = match std::fs::read(&list) {
            Ok(text) => text,
            Err(error) if is_missing(&error) => return,
            Err(error) => {
                self.problem(&list, &error);
                return;
            }
        };
        let names = match obsolete_names(&text) {
            Ok(names) => names,
            Err(error) => {
                self.problem(&list, &error);
                return;
            }
        };
        for name in names {
            if self.cancel.is_cancelled() {
                return;
            }
            self.walk_dir(&dir.join(name), Walk::Top, emit);
        }
    }

    /// `search="deep"`: files below the deep roots, from the listing shared by every deep
    /// action of the scan, by reference (the caller copies what it keeps). Problems met
    /// during that walk go to the first caller only.
    pub(crate) fn deep(&mut self, listing: &DeepListing, emit: &mut dyn FnMut(&Found)) {
        if self.cancel.is_cancelled() {
            return;
        }
        if !listing.reported.swap(true, Ordering::Relaxed) {
            for part in &listing.parts {
                self.problems.extend(part.problems.iter().cloned());
            }
        }
        for part in &listing.parts {
            if self.cancel.is_cancelled() {
                return;
            }
            // Parts taken from walk searches also list folders.
            for found in part
                .found
                .iter()
                .filter(|found| found.kind != ItemKind::Dir)
            {
                emit(found);
            }
        }
    }

    /// A claimed root: listed once (folders included) and shared with the deep walk and the
    /// other walks of the scan.
    fn walk_shared(
        &mut self,
        shared: &SharedWalks,
        root: &Path,
        files_only: bool,
        emit: &mut dyn FnMut(Found),
    ) {
        let key = path_key(root);
        let listing = if let Some(listing) = shared.get(&key) {
            listing
        } else {
            let listing = Arc::new(list(root, false, None, self.index, self.cancel));
            if self.cancel.is_cancelled() {
                return;
            }
            shared.put(key, Arc::clone(&listing));
            listing
        };
        self.problems.extend(listing.problems.iter().cloned());
        for found in &listing.found {
            if self.cancel.is_cancelled() {
                return;
            }
            if !(files_only && found.kind == ItemKind::Dir) {
                emit(found.clone());
            }
        }
    }

    /// Everything below `root` (not `root` itself), folders after their contents.
    fn walk_below(&mut self, root: &Path, files_only: bool, emit: &mut dyn FnMut(Found)) {
        let listing = list(root, files_only, None, self.index, self.cancel);
        if self.cancel.is_cancelled() {
            return;
        }
        self.problems.extend(listing.problems);
        for found in listing.found {
            emit(found);
        }
    }
}

/// The file in which VS Code lists the extension folders it has given up.
const OBSOLETE_LIST: &str = ".obsolete";

/// The names a `.obsolete` list marks `true` that are a plain folder name, in file order.
fn obsolete_names(text: &[u8]) -> Result<Vec<String>, serde_json::Error> {
    let list: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(text)?;
    Ok(list
        .into_iter()
        .filter(|(name, value)| value.as_bool() == Some(true) && plain_name(name))
        .map(|(name, _)| name)
        .collect())
}

/// One path component that names an entry of its folder and nothing else: no separator,
/// drive or stream, no `.` or `..`, and no trailing dot or space (Windows would drop it and
/// reach another entry).
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['\\', '/', ':', '*', '?'])
        && !name.ends_with(['.', ' '])
}

/// The files below the deep roots, listed once per scan and shared by every `search="deep"`
/// action (BleachBit's `DeepScan` also walks each root once for all searches). Folders that
/// walk searches claimed come from their listings instead of a second walk.
#[derive(Debug, Default)]
pub(crate) struct DeepListing {
    parts: Vec<Arc<Listing>>,
    reported: AtomicBool,
}

impl DeepListing {
    /// Lists the files below each root, leaving out the folders claimed in `shared` (and a
    /// root that is claimed itself); empty when cancelled.
    pub(crate) fn walk(
        roots: &[PathBuf],
        shared: &SharedWalks,
        index: Option<&Indexes>,
        cancel: &CancelToken,
    ) -> Self {
        let skip = (!shared.claims.is_empty()).then_some(&shared.claims);
        let mut listing = Listing::default();
        for root in roots {
            if cancel.is_cancelled() {
                return Self::default();
            }
            if skip.is_some_and(|skip| skip.contains(&path_key(root))) {
                continue;
            }
            let below = list(root, true, skip, index, cancel);
            listing.found.extend(below.found);
            listing.problems.extend(below.problems);
        }
        Self {
            parts: vec![Arc::new(listing)],
            reported: AtomicBool::new(false),
        }
    }

    /// Adds the listings of the claimed folders.
    pub(crate) fn with(mut self, parts: Vec<Arc<Listing>>) -> Self {
        self.parts.extend(parts);
        self
    }
}

/// Folders inside the deep roots that walk searches of the same scan also walk ("claims"):
/// the deep walk leaves them out, the first walk search lists them, and that listing serves
/// every other walk of the folder and the deep searches.
#[derive(Debug, Default)]
pub(crate) struct SharedWalks {
    /// Claimed folders, as [`path_key`]s; none inside another.
    claims: HashSet<String>,
    listings: Mutex<HashMap<String, Arc<Listing>>>,
}

impl SharedWalks {
    /// Claims `roots` (paths of folders inside the deep roots), dropping those inside another.
    pub(crate) fn new(roots: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut keys: Vec<String> = roots.into_iter().map(|root| path_key(&root)).collect();
        keys.sort();
        keys.dedup();
        let claims = keys
            .iter()
            .filter(|key| !keys.iter().any(|other| is_below(key, other)))
            .cloned()
            .collect();
        Self {
            claims,
            listings: Mutex::default(),
        }
    }

    fn get(&self, key: &str) -> Option<Arc<Listing>> {
        self.listings.lock().ok()?.get(key).cloned()
    }

    fn put(&self, key: String, listing: Arc<Listing>) {
        if let Ok(mut listings) = self.listings.lock() {
            listings.entry(key).or_insert(listing);
        }
    }

    /// The listing of every claimed folder: from the walk searches, or walked now when none
    /// of them walked it (an option not installed, say). Empty when cancelled.
    pub(crate) fn finish(
        &self,
        index: Option<&Indexes>,
        cancel: &CancelToken,
    ) -> Vec<Arc<Listing>> {
        let mut claims: Vec<&String> = self.claims.iter().collect();
        claims.sort();
        claims
            .into_iter()
            .map_while(|key| {
                if cancel.is_cancelled() {
                    return None;
                }
                Some(
                    self.get(key).unwrap_or_else(|| {
                        Arc::new(list(Path::new(key), true, None, index, cancel))
                    }),
                )
            })
            .collect()
    }
}

/// The key of a folder in claims: normalized and lower-case.
pub(crate) fn path_key(path: &Path) -> String {
    normalize(&path.to_string_lossy()).to_lowercase()
}

/// Whether `key` is strictly below the folder `folder` (both [`path_key`]s).
pub(crate) fn is_below(key: &str, folder: &str) -> bool {
    key.len() > folder.len()
        && key.starts_with(folder)
        && (folder.ends_with('\\') || key.as_bytes().get(folder.len()) == Some(&b'\\'))
}

/// Entries and problems found below one folder.
#[derive(Debug, Default)]
pub(crate) struct Listing {
    pub(crate) found: Vec<Found>,
    pub(crate) problems: Vec<(String, String)>,
}

/// Everything below `dir`: from `index` when it can place `dir`, walked otherwise.
fn list(
    dir: &Path,
    files_only: bool,
    skip: Option<&HashSet<String>>,
    index: Option<&Indexes>,
    cancel: &CancelToken,
) -> Listing {
    index
        .and_then(|index| index.list_below(dir, files_only, skip, cancel))
        .unwrap_or_else(|| list_below(dir, files_only, skip, cancel))
}

/// Lists everything below `dir`, walking sub-folders in parallel. Links are
/// listed but never descended (on Windows, junctions report as links too). Folders in
/// `skip` (as [`path_key`]s) are neither listed nor descended.
fn list_below(
    dir: &Path,
    files_only: bool,
    skip: Option<&HashSet<String>>,
    cancel: &CancelToken,
) -> Listing {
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
            if skip.is_some_and(|skip| skip.contains(&path_key(&sub.path))) {
                return Listing::default();
            }
            let mut child = list_below(&sub.path, files_only, skip, cancel);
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

    use super::{DeepListing, Found, Searcher, SharedWalks, Walk, is_below};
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

    /// An extension folder with two versions of `a.b`, a file in each, and `.obsolete`.
    fn extensions(list: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for version in ["a.b-1.0.0", "a.b-2.0.0"] {
            fs::create_dir_all(dir.path().join(version).join("out")).unwrap();
            fs::write(dir.path().join(version).join("out").join("x.js"), b"x").unwrap();
        }
        fs::write(dir.path().join(".obsolete"), list).unwrap();
        dir
    }

    #[test]
    fn obsolete_yields_only_the_listed_versions() {
        let dir = extensions(r#"{"a.b-1.0.0": true}"#);
        let (found, problems) = collect(|s, emit| s.obsolete(dir.path(), emit));
        assert_eq!(problems, 0);
        let got = names(dir.path(), &found);
        assert_eq!(got, ["a.b-1.0.0\\out\\x.js", "a.b-1.0.0\\out", "a.b-1.0.0"]);
    }

    #[test]
    fn obsolete_ignores_unsafe_false_and_missing_names() {
        let dir = extensions(
            r#"{"..": true, "..\\a.b-2.0.0": true, "C:\\x": true, "a.b-2.0.0.": true,
                "a.b-2.0.0": false, "gone-1.0.0": true, "": true}"#,
        );
        let (found, problems) = collect(|s, emit| s.obsolete(dir.path(), emit));
        assert_eq!((found.len(), problems), (0, 0));
    }

    #[test]
    fn obsolete_without_a_list_yields_nothing_and_a_bad_list_is_a_problem() {
        let dir = extensions("");
        fs::remove_file(dir.path().join(".obsolete")).unwrap();
        let (found, problems) = collect(|s, emit| s.obsolete(dir.path(), emit));
        assert_eq!((found.len(), problems), (0, 0));

        fs::write(dir.path().join(".obsolete"), "[not json").unwrap();
        let (found, problems) = collect(|s, emit| s.obsolete(dir.path(), emit));
        assert_eq!((found.len(), problems), (0, 1));
    }

    #[test]
    fn deep_walks_only_supplied_roots() {
        let dir = tree();
        let cancel = CancelToken::new();
        let none = SharedWalks::default();
        let empty = DeepListing::walk(&[], &none, None, &cancel);
        let (nothing, _) = collect(|s, emit| s.deep(&empty, &mut |f| emit(f.clone())));
        assert_eq!(nothing.len(), 0);
        let listing = DeepListing::walk(&[dir.path().to_path_buf()], &none, None, &cancel);
        let (found, _) = collect(|s, emit| s.deep(&listing, &mut |f| emit(f.clone())));
        assert_eq!(found.len(), 2);
        // Every deep action reads the same listing.
        let (again, _) = collect(|s, emit| s.deep(&listing, &mut |f| emit(f.clone())));
        assert_eq!(again, found);
    }

    #[test]
    fn claimed_folders_are_listed_once_and_shared_with_the_deep_walk() {
        let dir = tree();
        let root = dir.path().to_path_buf();
        let cancel = CancelToken::new();
        let shared = SharedWalks::new([root.join("T").join("sub"), root.join("T")]);
        // `T\sub` is inside `T`: only `T` is claimed.
        assert_eq!(shared.claims.len(), 1);
        let deep = DeepListing::walk(std::slice::from_ref(&root), &shared, None, &cancel);
        let (own, _) = collect(|s, emit| s.deep(&deep, &mut |f| emit(f.clone())));
        assert_eq!(
            own.len(),
            0,
            "the claimed folder is left to the walk search"
        );

        let pattern = root.join("T").display().to_string();
        let (walked, _) = {
            let mut searcher = Searcher::new(&cancel).sharing(&shared);
            let mut found = Vec::new();
            searcher.walk(&pattern, Walk::All, &mut |f| found.push(f));
            (found, searcher.problems.len())
        };
        assert_eq!(walked.len(), 3);
        let deep = deep.with(shared.finish(None, &cancel));
        let (files, _) = collect(|s, emit| s.deep(&deep, &mut |f| emit(f.clone())));
        let mut names = names(&root, &files);
        names.sort();
        assert_eq!(names, ["T\\a.txt", "T\\sub\\b.txt"]);
    }

    #[test]
    fn unwalked_claims_are_walked_when_the_scan_merges_them() {
        let dir = tree();
        let root = dir.path().to_path_buf();
        let cancel = CancelToken::new();
        let shared = SharedWalks::new([root.join("T")]);
        let deep = DeepListing::walk(std::slice::from_ref(&root), &shared, None, &cancel)
            .with(shared.finish(None, &cancel));
        let (files, _) = collect(|s, emit| s.deep(&deep, &mut |f| emit(f.clone())));
        assert_eq!(files.len(), 2);
    }

    #[test]
    fn below_needs_a_separator_boundary() {
        assert!(is_below(r"c:\users\me\temp", r"c:\users\me"));
        assert!(is_below(r"c:\x", r"c:\"));
        assert!(!is_below(r"c:\users\me2", r"c:\users\me"));
        assert!(!is_below(r"c:\users\me", r"c:\users\me"));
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
