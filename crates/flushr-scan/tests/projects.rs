//! The shipped `projects` cleaner against temporary trees: marker-checked artifact folders are
//! listed and measured one by one; look-alike folders and skipped folders are left alone.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

use flushr_core::rules::RuleSet;
use flushr_scan::{
    CancelToken, Environment, ItemKind, MemoryRegistry, OptionScan, ProjectRoots, ScanReport,
    ScanRequest, Scanner, Target,
};
use tempfile::TempDir;

fn projects() -> RuleSet {
    let (rules, report) = flushr_cleanerml::load_embedded();
    assert!(report.is_empty());
    RuleSet {
        cleaners: rules
            .cleaners
            .into_iter()
            .filter(|c| c.id.as_str() == "projects")
            .collect(),
    }
}

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

fn scan(root: &Path, skip: Vec<PathBuf>) -> ScanReport {
    let request = ScanRequest {
        projects: ProjectRoots {
            roots: vec![root.to_path_buf()],
            skip,
        },
        ..ScanRequest::default()
    };
    Scanner::new(
        &projects(),
        Environment::from_pairs([("USERPROFILE", root.to_string_lossy().as_ref())]),
        Box::new(MemoryRegistry::default()),
    )
    .scan(&request, None, &CancelToken::new())
}

fn option<'a>(report: &'a ScanReport, id: &str) -> &'a OptionScan {
    report
        .options
        .iter()
        .find(|o| o.option.as_str() == id)
        .unwrap_or_else(|| panic!("{id} scanned"))
}

fn paths(option: &OptionScan) -> Vec<PathBuf> {
    option
        .items
        .iter()
        .filter_map(|item| match &item.target {
            Target::Path { path } => Some(path.clone()),
            Target::Registry { .. } | Target::Native { .. } => None,
        })
        .collect()
}

#[test]
fn artifacts_are_listed_with_their_contents_and_measured_one_by_one() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let web = root.join("web");
    write(&web.join("package.json"), 2);
    write(&web.join(r"node_modules\a\index.js"), 100);
    write(&web.join(r"node_modules\b.js"), 20);
    // Nested node_modules inside the outer one belong to it.
    write(&web.join(r"node_modules\a\node_modules\c.js"), 3);
    fs::create_dir_all(web.join(".git")).unwrap();
    write(&web.join(r"packages\ui\package.json"), 2);
    write(&web.join(r"packages\ui\node_modules\d.js"), 7);
    // No package.json next to it: not a project folder.
    write(&root.join(r"notes\node_modules\keep.txt"), 5);

    let report = scan(root, Vec::new());
    let node = option(&report, "node_modules");
    let items = paths(node);
    assert!(items.contains(&web.join(r"node_modules\a\index.js")));
    assert!(items.contains(&web.join("node_modules")));
    assert!(items.contains(&web.join(r"packages\ui\node_modules\d.js")));
    assert!(items.iter().all(|p| !p.starts_with(root.join("notes"))));
    // The folder itself is listed after its contents.
    let folder = items
        .iter()
        .position(|p| *p == web.join("node_modules"))
        .unwrap();
    let file = items
        .iter()
        .position(|p| *p == web.join(r"node_modules\b.js"))
        .unwrap();
    assert!(file < folder);
    assert!(node.items.iter().any(|i| i.kind == ItemKind::Dir));

    let mut artifacts: Vec<(PathBuf, PathBuf, u64)> = node
        .artifacts
        .iter()
        .map(|a| (a.path.clone(), a.project.clone(), a.bytes.0))
        .collect();
    artifacts.sort();
    // Both artifacts belong to the repository that holds them.
    assert_eq!(
        artifacts,
        [
            (web.join("node_modules"), web.clone(), 123),
            (web.join(r"packages\ui\node_modules"), web.clone(), 7),
        ]
    );
    assert_eq!(node.bytes.0, 130);
    assert!(node.artifacts.iter().all(|a| a.last_activity.is_some()));
}

#[test]
fn markers_tell_build_folders_apart() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(&root.join(r"rs\Cargo.toml"), 1);
    write(&root.join(r"rs\target\debug\app.exe"), 10);
    write(&root.join(r"java\pom.xml"), 1);
    write(&root.join(r"java\target\app.jar"), 10);
    write(&root.join(r"cs\App.csproj"), 1);
    write(&root.join(r"cs\bin\App.dll"), 10);
    write(&root.join(r"cs\obj\App.dll"), 10);
    write(&root.join(r"py\.venv\pyvenv.cfg"), 1);
    write(&root.join(r"py\src\__pycache__\m.pyc"), 10);
    // Same names, but no marker next to them, or no pyvenv.cfg inside.
    write(&root.join(r"tools\bin\tool.exe"), 10);
    write(&root.join(r"other\target\x"), 10);
    write(&root.join(r"plain\venv\x"), 10);

    let report = scan(root, Vec::new());
    let artifacts = |id: &str| -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = option(&report, id)
            .artifacts
            .iter()
            .map(|a| a.path.strip_prefix(root).unwrap().to_path_buf())
            .collect();
        out.sort();
        out
    };
    assert_eq!(artifacts("rust_target"), [PathBuf::from(r"rs\target")]);
    assert_eq!(artifacts("maven_target"), [PathBuf::from(r"java\target")]);
    assert_eq!(
        artifacts("dotnet_build"),
        [PathBuf::from(r"cs\bin"), PathBuf::from(r"cs\obj")]
    );
    assert_eq!(artifacts("python_venv"), [PathBuf::from(r"py\.venv")]);
    assert_eq!(
        artifacts("python_cache"),
        [PathBuf::from(r"py\src\__pycache__")]
    );
}

#[test]
fn skipped_folders_and_empty_roots_yield_nothing() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(&root.join(r"AppData\app\package.json"), 1);
    write(&root.join(r"AppData\app\node_modules\x.js"), 10);
    let report = scan(root, vec![root.join("AppData")]);
    assert_eq!(option(&report, "node_modules").items, Vec::new());

    let none = Scanner::new(
        &projects(),
        Environment::from_pairs([("USERPROFILE", root.to_string_lossy().as_ref())]),
        Box::new(MemoryRegistry::default()),
    )
    .scan(&ScanRequest::default(), None, &CancelToken::new());
    assert!(none.options.iter().all(|o| o.items.is_empty()));
}

#[test]
fn rust_incremental_caches_sit_inside_target() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    write(&root.join(r"rs\Cargo.toml"), 1);
    write(&root.join(r"rs\target\debug\incremental\app-1\x.o"), 100);
    write(&root.join(r"rs\target\debug\deps\libdep.rlib"), 10);
    write(&root.join(r"other\target\debug\incremental\y.o"), 10);

    let report = scan(root, Vec::new());
    let artifacts = |id: &str| -> Vec<PathBuf> {
        option(&report, id)
            .artifacts
            .iter()
            .map(|a| a.path.strip_prefix(root).unwrap().to_path_buf())
            .collect()
    };
    assert_eq!(
        artifacts("rust_incremental"),
        [PathBuf::from(r"rs\target\debug\incremental")]
    );
    assert_eq!(artifacts("rust_target"), [PathBuf::from(r"rs\target")]);
    // `target` holds 110 bytes, 100 of them in the incremental cache: counted once.
    assert_eq!(option(&report, "rust_target").bytes.0, 110);
    assert_eq!(option(&report, "rust_incremental").bytes.0, 100);
    assert_eq!(report.total_bytes().0, 110);
}
