//! Flush behaviour against real temporary trees. Everything deleted here lives
//! inside a temporary folder created by the test itself.

// Test helpers and guards outside `#[test]` functions fail loudly on purpose.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use flushr_clean::{
    DeletionPlan, Depth, FlushEvent, FlushReport, Flusher, MemoryRegistryEditor, Mode,
    ProtectedPaths, RegistryEditor as _, SkipReason,
};
use flushr_core::rules::{CleanerId, RuleSet};
use flushr_scan::{
    CancelToken, Environment, MemoryRegistry, ScanReport, ScanRequest, Scanner, Selection, Target,
};
use tempfile::TempDir;

fn rules(body: &str) -> RuleSet {
    let xml = format!(r#"<cleaner id="demo"><label>Demo</label>{body}</cleaner>"#);
    let (rules, report) = flushr_cleanerml::load([("demo.xml", xml.as_str())]);
    assert_eq!(report.issues, Vec::new(), "fixture must load cleanly");
    rules
}

fn option(id: &str, actions: &str) -> String {
    format!(
        r#"<option id="{id}"><label>{id}</label><description>{id}</description>{actions}</option>"#
    )
}

fn walk_all(id: &str, folder: &str) -> String {
    option(
        id,
        &format!(r#"<action command="delete" search="walk.all" path="%LocalAppData%\{folder}"/>"#),
    )
}

fn scan_with(rules: &RuleSet, root: &Path, registry: MemoryRegistry) -> ScanReport {
    let env = Environment::from_pairs([("LOCALAPPDATA", root.to_string_lossy().as_ref())]);
    Scanner::new(rules, env, Box::new(registry)).scan(
        &ScanRequest::default(),
        None,
        &CancelToken::new(),
    )
}

fn scan(rules: &RuleSet, root: &Path) -> ScanReport {
    scan_with(rules, root, MemoryRegistry::default())
}

fn plan(report: &ScanReport) -> DeletionPlan {
    DeletionPlan::build(
        report,
        &Selection::All,
        &ProtectedPaths::new(),
        &BTreeMap::new(),
    )
}

fn flush(plan: &DeletionPlan, mode: Mode) -> FlushReport {
    let protected = ProtectedPaths::new();
    let registry = MemoryRegistryEditor::default();
    Flusher::new(&protected, &registry).execute(
        plan,
        &BTreeMap::new(),
        mode,
        None,
        &CancelToken::new(),
    )
}

fn write(path: &Path, bytes: usize) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

fn cache_tree() -> TempDir {
    let dir = TempDir::new().unwrap();
    write(&dir.path().join(r"App\Cache\a.tmp"), 100);
    write(&dir.path().join(r"App\Cache\sub\b.dat"), 50);
    write(&dir.path().join(r"App\Cache\sub\c.tmp"), 25);
    dir
}

fn skips(report: &FlushReport) -> Vec<SkipReason> {
    report.options[0]
        .skipped
        .iter()
        .map(|note| note.reason.clone())
        .collect()
}

#[cfg(windows)]
fn junction(link: &Path, target: &Path) {
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "mklink /J failed");
}

#[test]
fn flush_removes_planned_files_and_folders() {
    let dir = cache_tree();
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    assert_eq!(plan.bytes().0, 175);

    let report = flush(&plan, Mode::Execute);
    assert!(!report.dry_run);
    assert_eq!(report.freed().0, 175);
    assert_eq!(report.deleted(), 4, "three files and one folder");
    assert_eq!(report.failures(), 0);
    let cache = dir.path().join(r"App\Cache");
    assert!(cache.exists(), "walk.all keeps the folder itself");
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 0);
}

#[test]
fn hard_linked_files_free_their_bytes_with_their_last_link() {
    let dir = TempDir::new().unwrap();
    let store = dir.path().join(r"Tool\Store");
    // Also linked from a project, which keeps it: deleting the store's link frees nothing.
    write(&store.join("shared.js"), 100);
    let project = dir.path().join(r"Project\node_modules\shared.js");
    fs::create_dir_all(project.parent().unwrap()).unwrap();
    fs::hard_link(store.join("shared.js"), &project).unwrap();
    // Both links in the store: freed once, when the second goes, even when the two are
    // deleted at the same time.
    for pair in 0..50 {
        write(&store.join(format!("a{pair}.js")), 40);
        fs::hard_link(
            store.join(format!("a{pair}.js")),
            store.join(format!("b{pair}.js")),
        )
        .unwrap();
    }
    write(&store.join("alone.js"), 10);
    let rules = rules(&walk_all("store", r"Tool\Store"));
    let plan = plan(&scan(&rules, dir.path()));

    // Without the NTFS index the scan counts logical sizes; a dry run counts as the flush does.
    let dry = flush(&plan, Mode::DryRun);
    assert_eq!(dry.freed().0, 50 * 40 + 10);

    let report = flush(&plan, Mode::Execute);
    assert_eq!(report.failures(), 0);
    assert_eq!(
        report.freed().0,
        50 * 40 + 10,
        "40 per pair, 10 for alone.js"
    );
    assert_eq!(
        fs::read(&project).unwrap().len(),
        100,
        "the project keeps its file"
    );
    assert_eq!(fs::read_dir(&store).unwrap().count(), 0);
}

#[test]
fn a_dry_run_counts_links_spread_over_options_once() {
    let dir = TempDir::new().unwrap();
    let store = dir.path().join(r"Tool\Store\shared.js");
    write(&store, 40);
    let project = dir.path().join(r"Project\node_modules\shared.js");
    fs::create_dir_all(project.parent().unwrap()).unwrap();
    fs::hard_link(&store, &project).unwrap();
    let rules = rules(&format!(
        "{}{}",
        walk_all("store", r"Tool\Store"),
        walk_all("modules", r"Project\node_modules")
    ));
    let plan = plan(&scan(&rules, dir.path()));

    let dry = flush(&plan, Mode::DryRun);
    assert_eq!(dry.freed().0, 40, "the file once, at its last link");
    assert!(store.exists() && project.exists());
}

#[test]
fn dry_run_uses_the_same_plan_and_changes_nothing() {
    let dir = cache_tree();
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    fs::remove_file(dir.path().join(r"App\Cache\a.tmp")).unwrap();

    let report = flush(&plan, Mode::DryRun);
    assert!(report.dry_run);
    assert_eq!(report.freed().0, 75, "only files still passing the checks");
    assert!(dir.path().join(r"App\Cache\sub\b.dat").exists());
    assert_eq!(skips(&report), vec![SkipReason::Gone]);
}

#[test]
fn vanished_and_changed_items_are_skipped() {
    let dir = cache_tree();
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    fs::remove_file(dir.path().join(r"App\Cache\a.tmp")).unwrap();
    fs::remove_file(dir.path().join(r"App\Cache\sub\c.tmp")).unwrap();
    fs::create_dir(dir.path().join(r"App\Cache\sub\c.tmp")).unwrap();

    let report = flush(&plan, Mode::Execute);
    let skipped = skips(&report);
    assert!(skipped.contains(&SkipReason::Gone));
    assert!(skipped.contains(&SkipReason::Changed));
    assert!(skipped.contains(&SkipReason::NotEmpty), "sub keeps c.tmp");
    assert!(dir.path().join(r"App\Cache\sub\c.tmp").is_dir());
    assert!(!dir.path().join(r"App\Cache\sub\b.dat").exists());
}

#[test]
fn read_only_files_are_deleted_and_counted() {
    let dir = cache_tree();
    let file = dir.path().join(r"App\Cache\a.tmp");
    let mut permissions = fs::metadata(&file).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&file, permissions).unwrap();
    let rules = rules(&walk_all("cache", r"App\Cache"));

    let report = flush(&plan(&scan(&rules, dir.path())), Mode::Execute);
    assert!(!file.exists());
    assert_eq!(report.freed().0, 175);
}

#[test]
fn folders_with_unplanned_content_are_kept() {
    let dir = cache_tree();
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    write(&dir.path().join(r"App\Cache\sub\new.tmp"), 10);

    let report = flush(&plan, Mode::Execute);
    assert_eq!(skips(&report), vec![SkipReason::NotEmpty]);
    assert!(dir.path().join(r"App\Cache\sub\new.tmp").exists());
}

#[test]
fn large_caches_go_whole_with_folders_after_their_contents() {
    let dir = TempDir::new().unwrap();
    for top in 0..20 {
        for sub in 0..10 {
            for file in 0..5 {
                write(
                    &dir.path()
                        .join(format!(r"App\Cache\{top}\{sub}\{file}.tmp")),
                    3,
                );
            }
        }
    }
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    assert_eq!(plan.items(), 1_000 + 200 + 20);

    let report = flush(&plan, Mode::Execute);
    assert_eq!(report.deleted(), 1_220);
    assert_eq!(report.freed().0, 3_000);
    assert_eq!(skips(&report), Vec::new());
    let left: Vec<_> = fs::read_dir(dir.path().join(r"App\Cache"))
        .unwrap()
        .collect();
    assert!(left.is_empty(), "everything below the cache folder is gone");
}

#[test]
fn skipped_items_are_reported_in_plan_order() {
    let dir = TempDir::new().unwrap();
    for top in 0..8 {
        for file in 0..4 {
            write(&dir.path().join(format!(r"App\Cache\{top}\{file}.tmp")), 1);
        }
    }
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    let gone: Vec<_> = plan.options[0]
        .items
        .iter()
        .filter_map(|item| match &item.target {
            Target::Path { path } if path.extension().is_some() => Some(path.clone()),
            _ => None,
        })
        .step_by(3)
        .collect();
    for path in &gone {
        fs::remove_file(path).unwrap();
    }

    let report = flush(&plan, Mode::Execute);
    let skipped: Vec<_> = report.options[0]
        .skipped
        .iter()
        .map(|note| match &note.target {
            Target::Path { path } => path.clone(),
            other => panic!("unexpected target {other:?}"),
        })
        .collect();
    assert_eq!(skipped, gone);
}

#[cfg(windows)]
#[test]
fn files_held_open_are_skipped_in_use() {
    use std::os::windows::fs::OpenOptionsExt;

    let dir = cache_tree();
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(dir.path().join(r"App\Cache\sub\b.dat"))
        .unwrap();

    let report = flush(&plan, Mode::Execute);
    drop(held);
    let skipped = skips(&report);
    assert!(skipped.contains(&SkipReason::InUse));
    assert_eq!(report.freed().0, 125, "the other files are still removed");
    assert!(dir.path().join(r"App\Cache\sub\b.dat").exists());
}

#[cfg(windows)]
#[test]
fn junctions_are_removed_without_touching_their_target() {
    let dir = TempDir::new().unwrap();
    let precious = dir.path().join("Precious");
    write(&precious.join("keep.txt"), 10);
    fs::create_dir_all(dir.path().join(r"App\Cache")).unwrap();
    junction(&dir.path().join(r"App\Cache\link"), &precious);
    let rules = rules(&walk_all("cache", r"App\Cache"));

    let report = flush(&plan(&scan(&rules, dir.path())), Mode::Execute);
    assert_eq!(report.deleted(), 1);
    assert!(!dir.path().join(r"App\Cache\link").exists());
    assert!(precious.join("keep.txt").exists());
}

#[cfg(windows)]
#[test]
fn items_reached_through_a_link_are_skipped() {
    let dir = cache_tree();
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    // Swap the scanned folder for a junction to a look-alike folder.
    let decoy = dir.path().join("Decoy");
    write(&decoy.join(r"sub\b.dat"), 50);
    fs::rename(dir.path().join(r"App\Cache\sub"), dir.path().join("moved")).unwrap();
    junction(&dir.path().join(r"App\Cache\sub"), &decoy.join("sub"));

    let report = flush(&plan, Mode::Execute);
    assert!(skips(&report).contains(&SkipReason::LinkedPath));
    assert!(decoy.join(r"sub\b.dat").exists());
}

#[test]
fn protected_locations_are_refused_at_execution() {
    let dir = cache_tree();
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    let protected = ProtectedPaths::new().with(dir.path().join(r"App\Cache\sub"), Depth::Any);
    let registry = MemoryRegistryEditor::default();

    let report = Flusher::new(&protected, &registry).execute(
        &plan,
        &BTreeMap::new(),
        Mode::Execute,
        None,
        &CancelToken::new(),
    );
    assert_eq!(report.refused.len(), 3, "sub and its two files");
    assert!(dir.path().join(r"App\Cache\sub\b.dat").exists());
    assert!(!dir.path().join(r"App\Cache\a.tmp").exists());
}

#[test]
fn registry_values_are_deleted_alone() {
    let dir = TempDir::new().unwrap();
    let rules = rules(&option(
        "mru",
        r#"<action command="winreg" path="HKCU\Software\Demo" name="Last"/>"#,
    ));
    let scanned = scan_with(
        &rules,
        dir.path(),
        MemoryRegistry::default().with_value(r"HKCU\Software\Demo", "Last", "a.txt"),
    );
    let plan = plan(&scanned);
    let protected = ProtectedPaths::new();
    let registry = MemoryRegistryEditor::default()
        .with_value(r"HKCU\Software\Demo", "Last")
        .with_value(r"HKCU\Software\Demo", "Keep");

    let report = Flusher::new(&protected, &registry).execute(
        &plan,
        &BTreeMap::new(),
        Mode::Execute,
        None,
        &CancelToken::new(),
    );
    assert_eq!(report.deleted(), 1);
    let key = flushr_scan::RegKeyPath::parse(r"HKCU\Software\Demo").unwrap();
    assert!(!registry.value_exists(&key, "Last"));
    assert!(registry.value_exists(&key, "Keep"));
}

#[test]
fn other_commands_are_vacuumed_or_skipped() {
    let dir = TempDir::new().unwrap();
    write(&dir.path().join(r"App\notes.sqlite"), 64);
    write(&dir.path().join(r"App\History"), 64);
    let rules = rules(&format!(
        "{}{}",
        option(
            "vacuum",
            r#"<action command="sqlite.vacuum" search="file" path="%LocalAppData%\App\notes.sqlite"/>"#,
        ),
        option(
            "history",
            r#"<action command="chrome.history" search="file" path="%LocalAppData%\App\History"/>"#,
        ),
    ));
    let report = flush(&plan(&scan(&rules, dir.path())), Mode::Execute);
    let reason = |id: &str| {
        report
            .options
            .iter()
            .find(|o| o.option.as_str() == id)
            .unwrap()
            .skipped[0]
            .reason
            .clone()
    };
    assert_eq!(reason("vacuum"), SkipReason::NotSqlite);
    assert_eq!(reason("history"), SkipReason::Unrecognized);
    for name in ["notes.sqlite", "History"] {
        assert_eq!(
            fs::read(dir.path().join("App").join(name)).unwrap().len(),
            64
        );
    }
}

#[test]
fn running_sources_are_blocked() {
    let dir = cache_tree();
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    let protected = ProtectedPaths::new();
    let registry = MemoryRegistryEditor::default();
    let running = BTreeMap::from([(CleanerId::new("demo"), "demo.exe is running".to_owned())]);

    let report = Flusher::new(&protected, &registry).execute(
        &plan,
        &running,
        Mode::Execute,
        None,
        &CancelToken::new(),
    );
    assert_eq!(report.blocked.len(), 1);
    assert_eq!(report.blocked[0].reason, "demo.exe is running");
    assert!(dir.path().join(r"App\Cache\a.tmp").exists());
}

#[test]
fn events_frame_every_option() {
    let dir = cache_tree();
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    let protected = ProtectedPaths::new();
    let registry = MemoryRegistryEditor::default();
    let (sender, receiver) = crossbeam_channel::unbounded();

    Flusher::new(&protected, &registry).execute(
        &plan,
        &BTreeMap::new(),
        Mode::Execute,
        Some(&sender),
        &CancelToken::new(),
    );
    drop(sender);
    let events: Vec<FlushEvent> = receiver.iter().collect();
    assert_eq!(events.len(), 3);
    assert!(matches!(events[0], FlushEvent::OptionStarted { .. }));
    assert!(matches!(
        events[1],
        FlushEvent::OptionFinished { deleted: 4, .. }
    ));
    assert!(matches!(
        events[2],
        FlushEvent::Finished { cancelled: false }
    ));
}

#[test]
fn cancellation_stops_within_200_ms() {
    let dir = TempDir::new().unwrap();
    for index in 0..10_000 {
        write(&dir.path().join(format!(r"App\Cache\f{index}.tmp")), 1);
    }
    let rules = rules(&walk_all("cache", r"App\Cache"));
    let plan = plan(&scan(&rules, dir.path()));
    let protected = ProtectedPaths::new();
    let registry = MemoryRegistryEditor::default();
    let (sender, receiver) = crossbeam_channel::unbounded();
    let cancel = CancelToken::new();

    let (report, elapsed) = std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            Flusher::new(&protected, &registry).execute(
                &plan,
                &BTreeMap::new(),
                Mode::Execute,
                Some(&sender),
                &cancel,
            )
        });
        receiver.recv().unwrap();
        let started = Instant::now();
        cancel.cancel();
        let report = worker.join().unwrap();
        (report, started.elapsed())
    });
    assert!(report.cancelled);
    assert!(elapsed < Duration::from_millis(200), "took {elapsed:?}");
    assert!(report.deleted() < 10_000);
}
