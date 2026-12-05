//! Timing of a large flush inside a temporary folder. Ignored by default; run with
//! `cargo test --release -p flushr-clean --test perf -- --ignored --nocapture`.

// Test helpers fail loudly on purpose.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stderr,
    reason = "an on-demand timing test reports its figures on stderr"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

use flushr_clean::{DeletionPlan, Flusher, MemoryRegistryEditor, Mode, ProtectedPaths};
use flushr_core::rules::RuleSet;
use flushr_scan::{CancelToken, Environment, MemoryRegistry, ScanRequest, Scanner, Selection};

/// Folders and files per folder of the synthetic cache (shaped like a busy `%Temp%`).
const FOLDERS: usize = 4_000;
const FILES: usize = 5;

fn rules() -> RuleSet {
    let xml = r#"<cleaner id="demo"><label>Demo</label><option id="cache"><label>Cache</label><description>Cache</description><action command="delete" search="walk.all" path="%LocalAppData%\Cache"/></option></cleaner>"#;
    let (rules, report) = flushr_cleanerml::load([("demo.xml", xml)]);
    assert_eq!(report.issues, Vec::new(), "fixture must load cleanly");
    rules
}

fn fill(root: &Path) {
    for folder in 0..FOLDERS {
        let dir = root
            .join("Cache")
            .join(format!("{}", folder % 40))
            .join(format!("{folder}"));
        fs::create_dir_all(&dir).unwrap();
        for file in 0..FILES {
            fs::write(dir.join(format!("{file}.tmp")), b"0123456789").unwrap();
        }
    }
}

fn run(root: &tempfile::TempDir, mode: Mode) {
    let rules = rules();
    let env = Environment::from_pairs([("LOCALAPPDATA", root.path().to_string_lossy().as_ref())]);
    let scanner = Scanner::new(&rules, env, Box::new(MemoryRegistry::default()));
    let started = Instant::now();
    let report = scanner.scan(&ScanRequest::default(), None, &CancelToken::new());
    let scan_time = started.elapsed();
    let protected = ProtectedPaths::new();
    let plan = DeletionPlan::build(&report, &Selection::All, &protected, &BTreeMap::new());
    let registry = MemoryRegistryEditor::default();
    let started = Instant::now();
    let flushed = Flusher::new(&protected, &registry).execute(
        &plan,
        &BTreeMap::new(),
        mode,
        None,
        &CancelToken::new(),
    );
    eprintln!(
        "{mode:?}: {} items scanned in {scan_time:?}, {} done in {:?}",
        plan.items(),
        flushed.deleted(),
        started.elapsed()
    );
    assert_eq!(flushed.deleted(), plan.items() as u64);
}

#[test]
#[ignore = "timing; run on demand"]
fn large_flush_timing() {
    let root = tempfile::tempdir().unwrap();
    fill(root.path());
    for _ in 0..3 {
        run(&root, Mode::DryRun);
    }
    run(&root, Mode::Execute);
}
