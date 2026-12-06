//! Native System items run through fake operations only: these tests never
//! touch the real Recycle Bin, DNS cache or clipboard.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::io;
use std::sync::Mutex;

use std::path::PathBuf;

use flushr_clean::{
    DeletionPlan, FailReason, FlushReport, Flusher, ItemNote, MemoryRegistryEditor, Mode,
    NativeOps, NativeRun, OptionResult, ProtectedPaths, SkipReason,
};
use flushr_core::rules::{NativeCommand, RuleSet};
use flushr_core::size::ByteSize;
use flushr_scan::{
    CancelToken, Environment, MemoryRegistry, NativeProbe, ScanReport, ScanRequest, Scanner,
    Selection, Target,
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
            | NativeCommand::DockerAnonymousVolumes
            | NativeCommand::DockerStoppedContainers
            | NativeCommand::UvCachePrune
            | NativeCommand::DockerDisk
            | NativeCommand::WslDisks => 2_000,
        }))
    }
}

#[derive(Debug, Default)]
struct FakeOps {
    calls: Mutex<Vec<NativeCommand>>,
    fail: Option<NativeCommand>,
    /// A disk the WSL command finds in use, and whether it compacted another one.
    wsl_in_use: Option<(PathBuf, bool)>,
}

impl FakeOps {
    fn wsl_skipped(&self) -> Vec<ItemNote<SkipReason>> {
        self.wsl_in_use
            .iter()
            .map(|(path, _)| ItemNote {
                target: Target::Path { path: path.clone() },
                reason: SkipReason::InUse,
            })
            .collect()
    }
}

impl NativeOps for FakeOps {
    fn run(&self, command: NativeCommand) -> io::Result<NativeRun> {
        self.calls.lock().unwrap().push(command);
        if self.fail == Some(command) {
            return Err(io::Error::other("facility refused"));
        }
        if command != NativeCommand::WslDisks {
            return Ok(NativeRun::done(None));
        }
        // A compacted disk reports what it really freed.
        Ok(match &self.wsl_in_use {
            None => NativeRun::done(Some(123_456)),
            Some((_, compacted_another)) => NativeRun {
                acted: *compacted_another,
                freed: Some(if *compacted_another { 1_000 } else { 0 }),
                skipped: self.wsl_skipped(),
            },
        })
    }

    fn preview(&self, command: NativeCommand) -> NativeRun {
        if command != NativeCommand::WslDisks {
            return NativeRun::done(None);
        }
        NativeRun {
            acted: self.wsl_in_use.as_ref().is_none_or(|(_, other)| *other),
            freed: Some(999_999),
            skipped: self.wsl_skipped(),
        }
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
    assert_eq!(report.freed(), ByteSize(10_000));
    // Containers go first, so the image prunes can free what they held.
    let calls = ops.calls.lock().unwrap().clone();
    assert_eq!(
        calls,
        vec![
            NativeCommand::DockerStoppedContainers,
            NativeCommand::DockerBuildCache,
            NativeCommand::DockerDanglingImages,
            NativeCommand::DockerUnusedImages,
            NativeCommand::DockerAnonymousVolumes,
        ]
    );
}

#[test]
fn compacted_disks_report_what_they_really_freed() {
    let ops = FakeOps::default();
    let planned = plan(&scan(&virtual_disks()));
    let dry = flush(&planned, Some(&ops), Mode::DryRun);
    assert_eq!(dry.freed(), ByteSize(4_000));
    let report = flush(&planned, Some(&ops), Mode::Execute);
    // Docker's disk keeps the scan's figure; the WSL disks report their measured gain.
    assert_eq!(report.freed(), ByteSize(2_000 + 123_456));
}

fn virtual_disks() -> RuleSet {
    let (shipped, _) = flushr_cleanerml::load_embedded();
    RuleSet {
        cleaners: vec![shipped.cleaner("virtual_disks").unwrap().clone()],
    }
}

fn wsl_option(report: &FlushReport) -> &OptionResult {
    report
        .options
        .iter()
        .find(|option| option.option.as_str() == "wsl_disks")
        .unwrap()
}

fn ubuntu_in_use(compacted_another: bool) -> FakeOps {
    FakeOps {
        wsl_in_use: Some((PathBuf::from(r"C:\wsl\Ubuntu\ext4.vhdx"), compacted_another)),
        ..FakeOps::default()
    }
}

#[test]
fn a_disk_in_use_is_skipped_and_the_others_compacted() {
    let ops = ubuntu_in_use(true);
    let report = flush(&plan(&scan(&virtual_disks())), Some(&ops), Mode::Execute);
    let wsl = wsl_option(&report);
    assert_eq!(wsl.freed, ByteSize(1_000));
    assert_eq!(wsl.deleted, 1);
    assert_eq!(wsl.skipped, ops.wsl_skipped());
}

#[test]
fn every_disk_in_use_means_nothing_deleted() {
    let ops = ubuntu_in_use(false);
    let report = flush(&plan(&scan(&virtual_disks())), Some(&ops), Mode::Execute);
    let wsl = wsl_option(&report);
    assert_eq!(wsl.freed, ByteSize(0));
    assert_eq!(wsl.deleted, 0);
    assert_eq!(wsl.skipped.len(), 1);
    assert_eq!(wsl.failed, Vec::new());
}

#[test]
fn dry_run_previews_disks_in_use_without_running() {
    let ops = ubuntu_in_use(true);
    let report = flush(&plan(&scan(&virtual_disks())), Some(&ops), Mode::DryRun);
    assert_eq!(ops.calls.lock().unwrap().len(), 0);
    let wsl = wsl_option(&report);
    // A preview never measures: the planned bytes count.
    assert_eq!(wsl.freed, ByteSize(2_000));
    assert_eq!(wsl.deleted, 1);
    assert_eq!(wsl.skipped, ops.wsl_skipped());
}

/// The disks check themselves, so no running application blocks the whole source.
#[test]
fn virtual_disks_are_never_blocked_by_running_apps() {
    let env = Environment::from_pairs([("TEMP", r"C:\Temp")]);
    let id = flushr_core::rules::CleanerId::new("virtual_disks");
    let running = flushr_clean::RunningApps::detect(
        &virtual_disks(),
        &env,
        &flushr_clean::ProcessList::from_entries(
            [
                "vmmemWSL",
                "vmmem",
                "Docker Desktop.exe",
                "com.docker.backend.exe",
            ]
            .map(|process| (process, false)),
        ),
    );
    assert_eq!(running.reason(&id), None);
}
