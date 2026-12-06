//! Native System items run through fake operations only: these tests never
//! touch the real Recycle Bin, DNS cache or clipboard.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::io;
use std::sync::Mutex;

use flushr_clean::{
    DeletionPlan, FailReason, FlushReport, Flusher, MemoryRegistryEditor, Mode, NativeOps,
    ProtectedPaths, SkipReason,
};
use flushr_core::rules::{NativeCommand, RuleSet};
use flushr_core::size::ByteSize;
use flushr_scan::{
    CancelToken, Environment, MemoryRegistry, NativeProbe, ScanReport, ScanRequest, Scanner,
    Selection,
};

#[derive(Debug)]
struct FakeProbe;

impl NativeProbe for FakeProbe {
    fn probe(&self, command: NativeCommand) -> io::Result<Option<u64>> {
        Ok(Some(match command {
            NativeCommand::RecycleBin => 5_000,
            NativeCommand::DnsCache
            | NativeCommand::Clipboard
            | NativeCommand::ShellChangeNotify => 0,
            NativeCommand::DockerBuildCache
            | NativeCommand::DockerDanglingImages
            | NativeCommand::DockerUnusedImages
            | NativeCommand::DockerAnonymousVolumes => 2_000,
        }))
    }
}

#[derive(Debug, Default)]
struct FakeOps {
    calls: Mutex<Vec<NativeCommand>>,
    fail: Option<NativeCommand>,
}

impl NativeOps for FakeOps {
    fn run(&self, command: NativeCommand) -> io::Result<()> {
        self.calls.lock().unwrap().push(command);
        if self.fail == Some(command) {
            return Err(io::Error::other("facility refused"));
        }
        Ok(())
    }
}

fn rules() -> RuleSet {
    let option = |id: &str, command: &str| {
        format!(
            r#"<option id="{id}"><label>{id}</label><description>{id}</description><action command="{command}"/></option>"#
        )
    };
    let bin = option("recycle_bin", "flushr.recycle_bin");
    let dns = option("dns_cache", "flushr.dns_cache");
    // Listed twice so the plan has to keep it once.
    let clipboard = r#"<option id="clipboard"><label>c</label><description>c</description><action command="flushr.clipboard"/><action command="flushr.clipboard"/></option>"#;
    let xml =
        format!(r#"<cleaner id="system"><label>System</label>{bin}{dns}{clipboard}</cleaner>"#);
    let (rules, report) = flushr_cleanerml::load([("system.xml", xml.as_str())]);
    assert_eq!(report.issues, Vec::new());
    rules
}

fn scan(rules: &RuleSet) -> ScanReport {
    Scanner::new(
        rules,
        Environment::from_pairs([("TEMP", r"C:\Temp")]),
        Box::new(MemoryRegistry::default()),
    )
    .with_native(Box::new(FakeProbe))
    .scan(&ScanRequest::default(), None, &CancelToken::new())
}

fn plan(report: &ScanReport) -> DeletionPlan {
    DeletionPlan::build(
        report,
        &Selection::All,
        &ProtectedPaths::new(),
        &BTreeMap::new(),
    )
}

fn flush(plan: &DeletionPlan, ops: Option<&FakeOps>, mode: Mode) -> FlushReport {
    let protected = ProtectedPaths::new();
    let registry = MemoryRegistryEditor::default();
    let mut flusher = Flusher::new(&protected, &registry);
    if let Some(ops) = ops {
        flusher = flusher.with_native(ops);
    }
    flusher.execute(plan, &BTreeMap::new(), mode, None, &CancelToken::new())
}

#[test]
fn plan_counts_native_bytes_and_keeps_each_facility_once() {
    let rules = rules();
    let plan = plan(&scan(&rules));
    assert_eq!(plan.items(), 3);
    assert_eq!(plan.bytes(), ByteSize(5_000));
}

#[test]
fn without_operations_native_items_are_skipped() {
    let rules = rules();
    let report = flush(&plan(&scan(&rules)), None, Mode::Execute);
    assert_eq!(report.deleted(), 0);
    let skipped: Vec<_> = report
        .options
        .iter()
        .flat_map(|option| option.skipped.iter().map(|note| note.reason.clone()))
        .collect();
    assert_eq!(skipped.len(), 3);
    assert!(skipped.contains(&SkipReason::Unavailable {
        command: "flushr.recycle_bin".into()
    }));
}

#[test]
fn operations_run_once_per_facility() {
    let rules = rules();
    let ops = FakeOps::default();
    let report = flush(&plan(&scan(&rules)), Some(&ops), Mode::Execute);
    assert_eq!(report.freed(), ByteSize(5_000));
    assert_eq!(report.deleted(), 3);
    let mut calls = ops.calls.lock().unwrap().clone();
    calls.sort();
    assert_eq!(
        calls,
        vec![
            NativeCommand::RecycleBin,
            NativeCommand::DnsCache,
            NativeCommand::Clipboard
        ]
    );
}

#[test]
fn a_failing_facility_does_not_stop_the_others() {
    let rules = rules();
    let ops = FakeOps {
        fail: Some(NativeCommand::RecycleBin),
        ..FakeOps::default()
    };
    let report = flush(&plan(&scan(&rules)), Some(&ops), Mode::Execute);
    assert_eq!(report.failures(), 1);
    assert_eq!(report.deleted(), 2);
    let bin = report
        .options
        .iter()
        .find(|option| option.option.as_str() == "recycle_bin")
        .unwrap();
    assert_eq!(
        bin.failed[0].reason,
        FailReason::Io {
            message: "facility refused".into()
        }
    );
}

#[test]
fn dry_run_counts_planned_bytes_without_calling() {
    let rules = rules();
    let ops = FakeOps::default();
    let report = flush(&plan(&scan(&rules)), Some(&ops), Mode::DryRun);
    assert!(report.dry_run);
    assert_eq!(report.freed(), ByteSize(5_000));
    assert_eq!(ops.calls.lock().unwrap().len(), 0);
}

#[test]
fn docker_objects_flush_through_their_commands() {
    let (shipped, _) = flushr_cleanerml::load_embedded();
    let docker = RuleSet {
        cleaners: vec![shipped.cleaner("docker_engine").unwrap().clone()],
    };
    let ops = FakeOps::default();
    let report = flush(&plan(&scan(&docker)), Some(&ops), Mode::Execute);
    assert_eq!(report.freed(), ByteSize(8_000));
    let mut calls = ops.calls.lock().unwrap().clone();
    calls.sort();
    assert_eq!(
        calls,
        vec![
            NativeCommand::DockerBuildCache,
            NativeCommand::DockerDanglingImages,
            NativeCommand::DockerUnusedImages,
            NativeCommand::DockerAnonymousVolumes,
        ]
    );
}
