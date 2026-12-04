//! Synthetic-tree benchmark. Ignored by default; run it with
//! `cargo test --release -p flushr-scan --test bench -- --ignored --nocapture`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use std::fs;
use std::time::Instant;

use flushr_scan::{CancelToken, Environment, MemoryRegistry, ScanRequest, Scanner};
use tempfile::TempDir;

const FOLDERS: usize = 500;
const FILES_PER_FOLDER: usize = 100;

#[test]
#[ignore = "benchmark: creates 50 000 files"]
fn scans_fifty_thousand_files() {
    let dir = TempDir::new().unwrap();
    for folder in 0..FOLDERS {
        let path = dir.path().join(format!(r"App\Cache\{folder:03}"));
        fs::create_dir_all(&path).unwrap();
        for file in 0..FILES_PER_FOLDER {
            fs::write(path.join(format!("{file:03}.tmp")), [0_u8; 16]).unwrap();
        }
    }
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<cleaner id="bench">
  <label>Bench</label>
  <option id="cache">
    <label>Cache</label>
    <description>Cache</description>
    <action command="delete" search="walk.all" path="%LocalAppData%\App\Cache"/>
  </option>
</cleaner>"#;
    let (rules, report) = flushr_cleanerml::load([("bench.xml", xml)]);
    assert!(report.is_empty(), "{report:?}");
    let env = Environment::from_pairs([("LOCALAPPDATA", dir.path().to_str().unwrap())]);
    let scanner = Scanner::new(&rules, env, Box::new(MemoryRegistry::default()));

    let started = Instant::now();
    let report = scanner.scan(&ScanRequest::default(), None, &CancelToken::new());
    let elapsed = started.elapsed();

    let expected = (FOLDERS * FILES_PER_FOLDER) as u64;
    assert_eq!(report.total_files(), expected);
    eprintln!("scanned {expected} files in {elapsed:?}");
}
