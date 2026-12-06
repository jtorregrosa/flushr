//! Project artifact discovery for `flushr.project` actions.
//!
//! One pass over the project roots serves every project action of a scan. A folder qualifies
//! as an artifact when its name matches an action, the folder around it (the project) holds the
//! action's marker, and it holds the action's `inside` entry. A qualifying folder is not
//! searched further, so the outermost artifact wins: a Gradle `build` inside a `node_modules`
//! that qualifies is part of that `node_modules`. Links are never followed. Folders come from
//! the NTFS index when it can place a root, and are read from disk otherwise.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use flushr_core::rules::{Action, Search};
use rayon::prelude::*;

use crate::index::{IndexedDir, Indexes};
use crate::model::{CancelToken, ItemKind, ProjectRoots};
use crate::search::{GLOB_OPTIONS, is_below, path_key};

/// Folder names never searched, wherever they are. Other folders whose name starts with a
/// dot are not searched either, unless they are an artifact themselves.
const NEVER: [&str; 3] = [".git", "$recycle.bin", "system volume information"];

/// One `flushr.project` action, ready to match folders.
#[derive(Debug)]
pub(crate) struct ProjectSpec {
    /// Identifies the action (its address, stable for the scan).
    pub(crate) action: usize,
    /// The artifact path below the project folder, as components; the first is matched
    /// against folder names.
    parts: Vec<String>,
    marker: Option<glob::Pattern>,
    inside: Option<String>,
}

impl ProjectSpec {
    /// The spec of a `flushr.project` action, or `None` for any other action.
    pub(crate) fn of(action: &Action) -> Option<Self> {
        if action.search != Some(Search::Project) {
            return None;
        }
        let project = action.project.as_ref()?;
        let parts: Vec<String> = action
            .path
            .as_ref()?
            .raw()
            .split(['\\', '/'])
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect();
        if parts.is_empty() {
            return None;
        }
        let marker = match &project.marker {
            Some(marker) => Some(glob::Pattern::new(marker).ok()?),
            None => None,
        };
        Some(Self {
            action: Self::key(action),
            parts,
            marker,
            inside: project.inside.clone(),
        })
    }

    /// The key that ties found artifacts to their action.
    pub(crate) fn key(action: &Action) -> usize {
        std::ptr::from_ref(action) as usize
    }

    fn first(&self) -> String {
        self.parts
            .first()
            .map(|part| part.to_lowercase())
            .unwrap_or_default()
    }

    /// Whether `child` (a folder in `project`, whose entry names are `names`) is this spec's
    /// artifact; the artifact folder when it is.
    fn artifact(&self, project: &Path, names: &[String]) -> Option<PathBuf> {
        if let Some(marker) = &self.marker {
            let options = GLOB_OPTIONS;
            if !names.iter().any(|name| marker.matches_with(name, options)) {
                return None;
            }
        }
        let target = self
            .parts
            .iter()
            .fold(project.to_path_buf(), |path, part| path.join(part));
        if self.parts.len() > 1 && !is_plain_dir(&target) {
            return None;
        }
        if let Some(inside) = &self.inside
            && std::fs::symlink_metadata(target.join(inside)).is_err()
        {
            return None;
        }
        Some(target)
    }
}

/// A folder that exists and is not a link.
fn is_plain_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .is_ok_and(|metadata| metadata.is_dir() && !metadata.file_type().is_symlink())
}

/// An artifact found for one action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Discovered {
    pub(crate) action: usize,
    pub(crate) target: PathBuf,
    pub(crate) project: PathBuf,
}

/// The artifacts of one scan, shared by every project action, and when each project last
/// changed.
#[derive(Debug, Default)]
pub(crate) struct ProjectListing {
    pub(crate) found: Vec<Discovered>,
    activity: HashMap<String, Option<u64>>,
    problems: Vec<(String, String)>,
    reported: AtomicBool,
}

impl ProjectListing {
    /// When `project` last changed, in seconds since the Unix epoch.
    pub(crate) fn last_activity(&self, project: &Path) -> Option<u64> {
        self.activity.get(&path_key(project)).copied().flatten()
    }

    /// Problems met while discovering, handed out once.
    pub(crate) fn take_problems(&self) -> Vec<(String, String)> {
        if self.reported.swap(true, Ordering::Relaxed) {
            Vec::new()
        } else {
            self.problems.clone()
        }
    }
}

/// An entry of a folder being searched.
struct Child {
    name: OsString,
    kind: ItemKind,
    indexed: Option<IndexedDir>,
}

/// Where a folder's entries come from.
#[derive(Clone, Copy)]
enum Source {
    Disk,
    Index(IndexedDir),
}

struct Finder<'a> {
    by_name: HashMap<String, Vec<&'a ProjectSpec>>,
    skip: HashSet<String>,
    index: Option<&'a Indexes>,
    cancel: &'a CancelToken,
}

/// Finds the artifacts of `specs` below `roots`.
pub(crate) fn discover(
    specs: &[ProjectSpec],
    roots: &ProjectRoots,
    index: Option<&Indexes>,
    cancel: &CancelToken,
) -> ProjectListing {
    let mut by_name: HashMap<String, Vec<&ProjectSpec>> = HashMap::new();
    for spec in specs {
        by_name.entry(spec.first()).or_default().push(spec);
    }
    let skip: HashSet<String> = roots.skip.iter().map(|path| path_key(path)).collect();
    let search = Finder {
        by_name,
        skip,
        index,
        cancel,
    };
    let mut listing = ProjectListing::default();
    if specs.is_empty() {
        return listing;
    }
    let found: Vec<RootFindings> = distinct_roots(roots)
        .par_iter()
        .map(|root| {
            if !is_plain_dir(root) {
                return (
                    Vec::new(),
                    vec![(root.display().to_string(), "not a folder".to_owned())],
                );
            }
            let source = index
                .and_then(|index| index.locate(root))
                .map_or(Source::Disk, Source::Index);
            (search.visit(root, source, None), Vec::new())
        })
        .collect();
    for (discovered, problems) in found {
        listing.found.extend(discovered);
        listing.problems.extend(problems);
    }
    if cancel.is_cancelled() {
        return ProjectListing::default();
    }
    listing
        .found
        .sort_by_cached_key(|found| path_key(&found.target));
    listing
        .found
        .dedup_by(|a, b| path_key(&a.target) == path_key(&b.target));
    let projects: HashSet<String> = listing
        .found
        .iter()
        .map(|found| path_key(&found.project))
        .collect();
    listing.activity = projects
        .into_par_iter()
        .map(|key| {
            let activity = last_activity(Path::new(&key));
            (key, activity)
        })
        .collect();
    listing
}

/// What one root yielded: its artifacts, and problems as (path, message).
type RootFindings = (Vec<Discovered>, Vec<(String, String)>);

/// The roots without those another root already covers (a root below another is searched by
/// it, unless a skipped folder lies between them).
fn distinct_roots(roots: &ProjectRoots) -> Vec<PathBuf> {
    let keys: Vec<String> = roots.roots.iter().map(|root| path_key(root)).collect();
    let skips: Vec<String> = roots.skip.iter().map(|path| path_key(path)).collect();
    let mut out: Vec<PathBuf> = Vec::new();
    for (position, root) in roots.roots.iter().enumerate() {
        let key = &keys[position];
        let covered = keys.iter().enumerate().any(|(other, outer)| {
            let below = is_below(key, outer) || (outer == key && other < position);
            below
                && !skips
                    .iter()
                    .any(|skip| (skip == key || is_below(key, skip)) && is_below(skip, outer))
        });
        if !covered {
            out.push(root.clone());
        }
    }
    out
}

impl Finder<'_> {
    fn children(&self, dir: &Path, source: Source) -> Vec<Child> {
        if let (Source::Index(indexed), Some(index)) = (source, self.index) {
            return index
                .children(indexed)
                .into_iter()
                .map(|child| Child {
                    name: child.name,
                    kind: child.kind,
                    indexed: child.dir,
                })
                .collect();
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            // Folders the account may not read hold nothing it could clean.
            return Vec::new();
        };
        entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let file_type = entry.file_type().ok()?;
                let kind = if file_type.is_symlink() {
                    ItemKind::Link
                } else if file_type.is_dir() {
                    ItemKind::Dir
                } else {
                    ItemKind::File
                };
                Some(Child {
                    name: entry.file_name(),
                    kind,
                    indexed: None,
                })
            })
            .collect()
    }

    /// The artifacts below `dir`. `repository` is the nearest folder above holding `.git`.
    fn visit(&self, dir: &Path, source: Source, repository: Option<&Path>) -> Vec<Discovered> {
        if self.cancel.is_cancelled() {
            return Vec::new();
        }
        let children = self.children(dir, source);
        let names: Vec<String> = children
            .iter()
            .map(|child| child.name.to_string_lossy().into_owned())
            .collect();
        let repository = if names.iter().any(|name| name.eq_ignore_ascii_case(".git")) {
            Some(dir)
        } else {
            repository
        };
        let mut found = Vec::new();
        let mut deeper = Vec::new();
        for child in &children {
            if child.kind != ItemKind::Dir {
                continue;
            }
            let lower = child.name.to_string_lossy().to_lowercase();
            if NEVER.contains(&lower.as_str()) {
                continue;
            }
            let path = dir.join(&child.name);
            if self.skip.contains(&path_key(&path)) {
                continue;
            }
            // Every distinct artifact this folder holds: `target` for one action and
            // `target\debug\incremental` for another can both qualify. Two actions naming the
            // same folder (Gradle's two markers) yield it once.
            let mut artifacts: Vec<Discovered> = Vec::new();
            for spec in self.by_name.get(&lower).into_iter().flatten() {
                if let Some(target) = spec.artifact(dir, &names)
                    && !artifacts.iter().any(|found| found.target == target)
                {
                    artifacts.push(Discovered {
                        action: spec.action,
                        target,
                        project: repository.unwrap_or(dir).to_path_buf(),
                    });
                }
            }
            match (!artifacts.is_empty()).then_some(artifacts) {
                Some(artifacts) => found.extend(artifacts),
                // Hidden tool and settings folders (`.vscode`, `.cache`, `.platformio`) hold
                // installed tools, not projects.
                None if lower.starts_with('.') => {}
                None => {
                    let source = match (source, child.indexed) {
                        (Source::Index(_), Some(indexed)) => Source::Index(indexed),
                        _ => Source::Disk,
                    };
                    deeper.push((path, source));
                }
            }
        }
        let below: Vec<Vec<Discovered>> = deeper
            .into_par_iter()
            .map(|(path, source)| self.visit(&path, source, repository))
            .collect();
        found.extend(below.into_iter().flatten());
        found
    }
}

/// When `project` last changed: the newest change time of its own files (not folders, so
/// build output does not count) and of its Git index, in seconds since the Unix epoch.
fn last_activity(project: &Path) -> Option<u64> {
    let seconds = |metadata: std::fs::Metadata| {
        metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|elapsed| elapsed.as_secs())
    };
    let files = std::fs::read_dir(project)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            if metadata.is_file() {
                seconds(metadata)
            } else {
                None
            }
        });
    let git = std::fs::metadata(project.join(".git").join("index"))
        .ok()
        .and_then(seconds);
    files.chain(git).max()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use flushr_core::rules::{Action, ActionKind, Filter, PathTemplate, ProjectMatch, Search};

    use super::*;

    fn action(path: &str, marker: Option<&str>, inside: Option<&str>) -> Action {
        Action {
            kind: ActionKind::Delete,
            search: Some(Search::Project),
            path: Some(PathTemplate::parse(path).unwrap()),
            filter: Filter::default(),
            project: Some(ProjectMatch {
                marker: marker.map(str::to_owned),
                inside: inside.map(str::to_owned),
            }),
        }
    }

    fn touch(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"x").unwrap();
    }

    fn found(listing: &ProjectListing, root: &Path) -> Vec<String> {
        listing
            .found
            .iter()
            .map(|found| {
                found
                    .target
                    .strip_prefix(root)
                    .unwrap()
                    .display()
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn markers_decide_and_the_outermost_artifact_wins() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        touch(&root.join(r"web\package.json"));
        touch(&root.join(r"web\node_modules\rn\android\build.gradle"));
        touch(&root.join(r"web\node_modules\rn\android\build\out.bin"));
        touch(&root.join(r"web\node_modules\inner\package.json"));
        touch(&root.join(r"web\node_modules\inner\node_modules\x.js"));
        // No marker: an ordinary folder named node_modules.
        touch(&root.join(r"notes\node_modules\a.txt"));
        touch(&root.join(r"app\build.gradle.kts"));
        touch(&root.join(r"app\build\b.bin"));
        let node = action("node_modules", Some("package.json"), None);
        let gradle = action("build", Some("build.gradle*"), None);
        let specs: Vec<ProjectSpec> = [&node, &gradle]
            .iter()
            .filter_map(|action| ProjectSpec::of(action))
            .collect();
        let roots = ProjectRoots {
            roots: vec![root.to_path_buf()],
            skip: Vec::new(),
        };
        let listing = discover(&specs, &roots, None, &CancelToken::new());
        assert_eq!(found(&listing, root), [r"app\build", r"web\node_modules"]);
        assert_eq!(listing.found[1].action, ProjectSpec::key(&node));
        assert_eq!(listing.found[0].action, ProjectSpec::key(&gradle));
    }

    #[test]
    fn inside_entries_nested_paths_and_skipped_folders() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        touch(&root.join(r"py\.venv\pyvenv.cfg"));
        touch(&root.join(r"py\venv\not-a-venv.txt"));
        touch(&root.join(r"ng\angular.json"));
        touch(&root.join(r"ng\.angular\cache\c.bin"));
        touch(&root.join(r"skipped\.venv\pyvenv.cfg"));
        // Hidden tool folders are not searched: they hold installed tools, not projects.
        touch(&root.join(r".tools\ext\.venv\pyvenv.cfg"));
        let venv = action(".venv", None, Some("pyvenv.cfg"));
        let venv2 = action("venv", None, Some("pyvenv.cfg"));
        let angular = action(r".angular\cache", Some("angular.json"), None);
        let specs: Vec<ProjectSpec> = [&venv, &venv2, &angular]
            .iter()
            .filter_map(|action| ProjectSpec::of(action))
            .collect();
        let roots = ProjectRoots {
            roots: vec![root.to_path_buf()],
            skip: vec![root.join("skipped")],
        };
        let listing = discover(&specs, &roots, None, &CancelToken::new());
        assert_eq!(found(&listing, root), [r"ng\.angular\cache", r"py\.venv"]);
    }

    #[test]
    fn projects_are_repositories_and_carry_their_activity() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join(r"repo\.git")).unwrap();
        touch(&root.join(r"repo\.git\index"));
        touch(&root.join(r"repo\packages\a\package.json"));
        touch(&root.join(r"repo\packages\a\node_modules\x.js"));
        touch(&root.join(r"loose\package.json"));
        touch(&root.join(r"loose\node_modules\y.js"));
        let node = action("node_modules", Some("package.json"), None);
        let specs: Vec<ProjectSpec> = ProjectSpec::of(&node).into_iter().collect();
        let roots = ProjectRoots {
            roots: vec![root.to_path_buf()],
            skip: Vec::new(),
        };
        let listing = discover(&specs, &roots, None, &CancelToken::new());
        let projects: Vec<PathBuf> = listing.found.iter().map(|f| f.project.clone()).collect();
        assert_eq!(projects, [root.join("loose"), root.join("repo")]);
        assert!(listing.last_activity(&root.join("repo")).is_some());
        assert!(listing.last_activity(&root.join("loose")).is_some());
    }

    #[test]
    fn nested_roots_are_searched_once_unless_a_skip_cuts_them_off() {
        let roots = ProjectRoots {
            roots: vec![
                PathBuf::from(r"C:\"),
                PathBuf::from(r"C:\Users\ana"),
                PathBuf::from(r"C:\Repos"),
            ],
            skip: vec![PathBuf::from(r"C:\Users")],
        };
        assert_eq!(
            distinct_roots(&roots),
            [PathBuf::from(r"C:\"), PathBuf::from(r"C:\Users\ana")]
        );
    }
}
