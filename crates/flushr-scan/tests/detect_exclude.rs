//! Detection and exclusions (used by community winapp2 rules).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::Path;

use flushr_core::rules::{Detection, Exclusion, PathTemplate, Pattern, RuleSet};
use flushr_scan::{
    CancelToken, Environment, MemoryRegistry, OptionStatus, ScanReport, ScanRequest, Scanner,
    Target,
};
use tempfile::TempDir;

/// One cleaner `demo` with one option `cache` walking `%LocalAppData%\App`.
fn rules() -> RuleSet {
    let xml = r#"<cleaner id="demo"><label>Demo</label>
        <option id="cache"><label>Cache</label><description>Cache</description>
        <action command="delete" search="walk.files" path="%LocalAppData%\App"/>
        </option></cleaner>"#;
    let (rules, report) = flushr_cleanerml::load([("demo.xml", xml)]);
    assert!(report.is_empty(), "{report:?}");
    rules
}

fn option_mut(rules: &mut RuleSet) -> &mut flushr_core::rules::CleanerOption {
    &mut rules.cleaners[0].options[0]
}

fn tree() -> TempDir {
    let dir = TempDir::new().unwrap();
    for file in [
        r"App\a.tmp",
        r"App\Keep\b.tmp",
        r"App\x\a.db",
        r"App\x\a.tmp",
    ] {
        let path = dir.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"data").unwrap();
    }
    dir
}

fn scan(rules: &RuleSet, root: &Path, registry: MemoryRegistry) -> ScanReport {
    let env = Environment::from_pairs([("LOCALAPPDATA", root.to_string_lossy().as_ref())]);
    Scanner::new(rules, env, Box::new(registry)).scan(
        &ScanRequest::default(),
        None,
        &CancelToken::new(),
    )
}

fn found(report: &ScanReport, root: &Path) -> Vec<String> {
    let mut found: Vec<String> = report.options[0]
        .items
        .iter()
        .filter_map(|item| match &item.target {
            Target::Path { path } => Some(
                path.strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            ),
            Target::Registry { .. } | Target::Native { .. } => None,
        })
        .collect();
    found.sort();
    found
}

#[test]
fn undetected_options_yield_nothing() {
    let dir = tree();
    let mut rules = rules();
    option_mut(&mut rules).detect = vec![Detection::RegistryKey(r"HKCU\Software\App".into())];
    let report = scan(&rules, dir.path(), MemoryRegistry::default());
    assert_eq!(report.options[0].status, OptionStatus::Complete);
    assert_eq!(report.options[0].items.len(), 0);
    assert_eq!(report.issues.len(), 0);

    let registry = MemoryRegistry::default().with_key(r"HKCU\Software\App");
    let report = scan(&rules, dir.path(), registry);
    assert_eq!(report.options[0].files, 4);
}

#[test]
fn path_detection_uses_patterns() {
    let dir = tree();
    let mut rules = rules();
    let detect = |raw: &str| Detection::Path(PathTemplate::parse(raw).unwrap());
    option_mut(&mut rules).detect = vec![detect(r"%LocalAppData%\Nothing*")];
    let report = scan(&rules, dir.path(), MemoryRegistry::default());
    assert_eq!(report.options[0].items.len(), 0);

    fs::create_dir(dir.path().join("App2")).unwrap();
    option_mut(&mut rules).detect = vec![
        detect(r"%NoSuchVariable%\App"),
        detect(r"%LocalAppData%\App*"),
    ];
    let report = scan(&rules, dir.path(), MemoryRegistry::default());
    assert_eq!(report.options[0].files, 4);
    assert_eq!(report.issues.len(), 0);
}

#[test]
fn excluded_folders_are_left_out() {
    let dir = tree();
    let mut rules = rules();
    option_mut(&mut rules).actions[0].filter.exclude = vec![Exclusion {
        path: PathTemplate::parse(r"%LocalAppData%\app\keep").unwrap(),
        names: Vec::new(),
    }];
    let report = scan(&rules, dir.path(), MemoryRegistry::default());
    assert_eq!(
        found(&report, dir.path()),
        [r"App\a.tmp", r"App\x\a.db", r"App\x\a.tmp"]
    );
}

#[test]
fn excluded_file_patterns_are_left_out() {
    let dir = tree();
    let mut rules = rules();
    option_mut(&mut rules).actions[0].filter.exclude = vec![Exclusion {
        path: PathTemplate::parse(r"%LocalAppData%\App\*").unwrap(),
        names: vec![Pattern::new(r"^(?:.*\.db)$").unwrap()],
    }];
    let report = scan(&rules, dir.path(), MemoryRegistry::default());
    assert_eq!(
        found(&report, dir.path()),
        [r"App\Keep\b.tmp", r"App\a.tmp", r"App\x\a.tmp"]
    );
}

#[test]
fn unexpandable_exclusions_skip_the_action() {
    let dir = tree();
    let mut rules = rules();
    option_mut(&mut rules).actions[0].filter.exclude = vec![Exclusion {
        path: PathTemplate::parse(r"%NoSuchVariable%\Keep").unwrap(),
        names: Vec::new(),
    }];
    let report = scan(&rules, dir.path(), MemoryRegistry::default());
    assert_eq!(report.options[0].items.len(), 0);
    assert_eq!(report.issues.len(), 1);
}
