//! Native items come from an injected probe; custom locations scan like any
//! other cleaner.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use flushr_core::rules::{NativeCommand, RuleSet, custom_cleaner};
use flushr_scan::{
    CancelToken, Environment, ItemKind, MemoryRegistry, NativeProbe, Operation, ScanReport,
    ScanRequest, Scanner, Target,
};
use tempfile::TempDir;

fn native_rules() -> RuleSet {
    let xml = r#"<cleaner id="system"><label>System</label>
<option id="recycle_bin"><label>Recycle Bin</label><description>d</description><action command="flushr.recycle_bin"/></option>
<option id="dns_cache"><label>DNS</label><description>d</description><action command="flushr.dns_cache"/></option>
<option id="clipboard"><label>Clipboard</label><description>d</description><action command="flushr.clipboard"/></option>
</cleaner>"#;
    let (rules, report) = flushr_cleanerml::load([("system.xml", xml)]);
    assert_eq!(report.issues, Vec::new());
    rules
}

#[derive(Debug)]
struct FakeProbe {
    bin: io::Result<Option<u64>>,
    clipboard: Option<u64>,
}

impl NativeProbe for FakeProbe {
    fn probe(&self, command: NativeCommand) -> io::Result<Option<u64>> {
        match command {
            NativeCommand::RecycleBin => match &self.bin {
                Ok(value) => Ok(*value),
                Err(error) => Err(io::Error::new(error.kind(), error.to_string())),
            },
            NativeCommand::DnsCache | NativeCommand::ShellChangeNotify => Ok(Some(0)),
            NativeCommand::Clipboard => Ok(self.clipboard),
            NativeCommand::DockerBuildCache
            | NativeCommand::DockerDanglingImages
            | NativeCommand::DockerUnusedImages
            | NativeCommand::DockerAnonymousVolumes
            | NativeCommand::DockerStoppedContainers
            | NativeCommand::UvCachePrune
            | NativeCommand::DockerDisk
            | NativeCommand::WslDisks => Ok(None),
        }
    }
}

fn scan(rules: &RuleSet, probe: Option<FakeProbe>) -> ScanReport {
    let mut scanner = Scanner::new(
        rules,
        Environment::from_pairs([("TEMP", r"C:\Temp")]),
        Box::new(MemoryRegistry::default()),
    );
    if let Some(probe) = probe {
        scanner = scanner.with_native(Box::new(probe));
    }
    scanner.scan(&ScanRequest::default(), None, &CancelToken::new())
}

fn option<'r>(report: &'r ScanReport, id: &str) -> &'r flushr_scan::OptionScan {
    report
        .options
        .iter()
        .find(|o| o.option.as_str() == id)
        .unwrap()
}

#[test]
fn native_items_come_from_the_probe() {
    let report = scan(
        &native_rules(),
        Some(FakeProbe {
            bin: Ok(Some(5_000)),
            clipboard: Some(0),
        }),
    );
    let bin = option(&report, "recycle_bin");
    assert_eq!(bin.items.len(), 1);
    let item = &bin.items[0];
    assert_eq!(item.kind, ItemKind::Native);
    assert_eq!(item.bytes, 5_000);
    assert_eq!(
        item.target,
        Target::Native {
            command: "flushr.recycle_bin".into()
        }
    );
    assert_eq!(
        item.operation,
        Operation::Modify {
            command: "flushr.recycle_bin".into()
        }
    );
    assert_eq!(bin.bytes.0, 5_000);
    assert_eq!(bin.files, 0);
    assert_eq!(option(&report, "dns_cache").items.len(), 1);
    assert_eq!(option(&report, "clipboard").items.len(), 1);
    assert_eq!(report.total_bytes().0, 5_000);
    assert_eq!(report.issues.len(), 0);
}

#[test]
fn empty_facilities_have_no_items() {
    let report = scan(
        &native_rules(),
        Some(FakeProbe {
            bin: Ok(None),
            clipboard: None,
        }),
    );
    assert_eq!(option(&report, "recycle_bin").items.len(), 0);
    assert_eq!(option(&report, "clipboard").items.len(), 0);
    assert_eq!(option(&report, "dns_cache").items.len(), 1);
}

#[test]
fn without_a_probe_nothing_is_listed_or_reported() {
    let report = scan(&native_rules(), None);
    assert!(report.options.iter().all(|o| o.items.is_empty()));
    assert_eq!(report.issues.len(), 0);
}

#[test]
fn probe_failures_become_scan_issues() {
    let report = scan(
        &native_rules(),
        Some(FakeProbe {
            bin: Err(io::Error::other("shell unavailable")),
            clipboard: None,
        }),
    );
    assert_eq!(option(&report, "recycle_bin").items.len(), 0);
    assert_eq!(report.issues.len(), 1);
    assert_eq!(report.issues[0].path, "flushr.recycle_bin");
    assert!(report.issues[0].message.contains("shell unavailable"));
}

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

#[test]
fn custom_locations_list_files_and_folder_contents_never_the_folder() {
    let dir = TempDir::new().unwrap();
    let logs = dir.path().join("Logs");
    write(&logs.join("a.log"), 10);
    write(&logs.join(r"old\b.log"), 20);
    let single = dir.path().join("single.txt");
    write(&single, 5);

    let locations = vec![
        logs.to_string_lossy().into_owned(),
        single.to_string_lossy().into_owned(),
        r"%Temp%\ignored".to_owned(),
    ];
    let rules = RuleSet {
        cleaners: vec![custom_cleaner(&locations).unwrap()],
    };
    let report = scan(&rules, None);
    let custom = option(&report, "locations");
    let mut paths: Vec<PathBuf> = custom
        .items
        .iter()
        .filter_map(|item| match &item.target {
            Target::Path { path } => Some(path.clone()),
            Target::Registry { .. } | Target::Native { .. } => None,
        })
        .collect();
    paths.sort();
    let mut expected = vec![
        logs.join("a.log"),
        logs.join("old"),
        logs.join(r"old\b.log"),
        single.clone(),
    ];
    expected.sort();
    assert_eq!(paths, expected);
    assert_eq!(custom.bytes.0, 35);
    assert_eq!(report.issues.len(), 0);
}
