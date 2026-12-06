//! Scanner behaviour against real temporary trees, with inline CleanerML rules.

// Test helpers and guards outside `#[test]` functions fail loudly on purpose.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use flushr_core::rules::{CleanerId, OptionId, RuleSet};
use flushr_scan::{
    CancelToken, Environment, ItemKind, MemoryRegistry, NtfsVolume, NtfsVolumes, Operation,
    OptionRef, OptionStatus, ScanEvent, ScanReport, ScanRequest, Scanner, Selection, Target,
};
use tempfile::TempDir;

/// Rules from one inline cleaner body (everything inside `<cleaner id="demo">`).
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

fn env(root: &Path) -> Environment {
    Environment::from_pairs([("LOCALAPPDATA", root.to_string_lossy().as_ref())])
}

fn scan_with(rules: &RuleSet, root: &Path, registry: MemoryRegistry) -> ScanReport {
    Scanner::new(rules, env(root), Box::new(registry)).scan(
        &ScanRequest::default(),
        None,
        &CancelToken::new(),
    )
}

fn scan(rules: &RuleSet, root: &Path) -> ScanReport {
    scan_with(rules, root, MemoryRegistry::default())
}

fn write(path: &Path, bytes: usize) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, vec![b'x'; bytes]).unwrap();
}

fn paths(report: &ScanReport, option: usize) -> Vec<PathBuf> {
    report.options[option]
        .items
        .iter()
        .filter_map(|item| match &item.target {
            Target::Path { path } => Some(path.clone()),
            Target::Registry { .. } | Target::Native { .. } => None,
        })
        .collect()
}

/// A cache folder with two files in a subfolder and one at the top.
fn cache_tree() -> TempDir {
    let dir = TempDir::new().unwrap();
    write(&dir.path().join(r"App\Cache\a.tmp"), 100);
    write(&dir.path().join(r"App\Cache\sub\b.dat"), 50);
    write(&dir.path().join(r"App\Cache\sub\c.tmp"), 25);
    dir
}

#[test]
fn walk_measures_files_and_leaves_them_in_place() {
    let dir = cache_tree();
    let rules = rules(&option(
        "cache",
        r#"<action command="delete" search="walk.all" path="%LocalAppData%\App\Cache"/>"#,
    ));
    let report = scan(&rules, dir.path());
    assert!(!report.cancelled);
    let cache = &report.options[0];
    assert_eq!(cache.status, OptionStatus::Complete);
    assert_eq!(cache.files, 3);
    assert_eq!(cache.bytes.0, 175);
    assert_eq!(cache.items.len(), 4, "three files and the sub folder");
    let dirs: Vec<_> = cache
        .items
        .iter()
        .filter(|i| i.kind == ItemKind::Dir)
        .collect();
    assert_eq!(dirs.len(), 1);
    // Read-only: everything is still there.
    assert!(dir.path().join(r"App\Cache\sub\b.dat").exists());
    assert_eq!(report.total_bytes().0, 175);
}

#[test]
fn present_cleaners_are_those_that_found_something() {
    let dir = cache_tree();
    let cleaner = |id: &str, path: &str| {
        format!(
            r#"<cleaner id="{id}"><label>{id}</label>{}</cleaner>"#,
            option(
                "cache",
                &format!(r#"<action command="delete" search="walk.all" path="{path}"/>"#)
            )
        )
    };
    let found = cleaner("found", r"%LocalAppData%\App\Cache");
    let absent = cleaner("absent", r"%LocalAppData%\Missing");
    let (rules, load) = flushr_cleanerml::load([
        ("found.xml", found.as_str()),
        ("absent.xml", absent.as_str()),
    ]);
    assert_eq!(load.issues, Vec::new());
    let report = scan(&rules, dir.path());
    let present: Vec<_> = report.present_cleaners().into_iter().collect();
    assert_eq!(present, vec![CleanerId::new("found")]);
}

#[test]
fn glob_variables_expand_to_every_combination() {
    let dir = TempDir::new().unwrap();
    write(&dir.path().join(r"Browser\Default\Cache\x"), 10);
    write(&dir.path().join(r"Browser\Profile 1\Cache\y"), 20);
    write(&dir.path().join(r"Browser\Other\Cache\z"), 40);
    let rules = rules(&format!(
        r#"<var name="profile"><value>%LocalAppData%\Browser\Default</value><value search="glob">%LocalAppData%\Browser\Profile *</value></var>{}"#,
        option(
            "cache",
            r#"<action command="delete" search="walk.files" path="$$profile$$\Cache"/>"#,
        )
    ));
    let report = scan(&rules, dir.path());
    assert_eq!(report.options[0].bytes.0, 30);
    assert_eq!(report.issues, Vec::new());
}

#[test]
fn filters_apply_to_names_and_types() {
    let dir = cache_tree();
    let rules = rules(&option(
        "tmp",
        r#"<action command="delete" search="walk.all" path="%LocalAppData%\App\Cache" regex="\.TMP$" type="f"/>"#,
    ));
    let report = scan(&rules, dir.path());
    let mut found = paths(&report, 0);
    found.sort();
    assert_eq!(
        found,
        vec![
            dir.path().join(r"App\Cache\a.tmp"),
            dir.path().join(r"App\Cache\sub\c.tmp")
        ]
    );
}

#[test]
fn duplicate_matches_are_listed_once() {
    let dir = cache_tree();
    let rules = rules(&option(
        "cache",
        r#"<action command="delete" search="file" path="%LocalAppData%\App\Cache\a.tmp"/>
           <action command="delete" search="glob" path="%LocalAppData%\app\cache\*.tmp"/>"#,
    ));
    let report = scan(&rules, dir.path());
    assert_eq!(report.options[0].items.len(), 1);
    assert_eq!(report.options[0].bytes.0, 100);
}

#[test]
fn unresolvable_paths_are_reported_and_skipped() {
    let dir = cache_tree();
    let rules = rules(&option(
        "odd",
        r#"<action command="delete" search="file" path="%NoSuchVariable%\x"/>
           <action command="delete" search="file" path="%LocalAppData%\App\Cache\a.tmp"/>"#,
    ));
    let report = scan(&rules, dir.path());
    assert_eq!(report.options[0].files, 1);
    assert_eq!(report.issues.len(), 1);
    assert_eq!(report.issues[0].path, r"%NoSuchVariable%\x");
    assert_eq!(report.issues[0].option, Some(OptionId::new("odd")));
}

#[test]
fn other_commands_are_listed_without_bytes() {
    let dir = TempDir::new().unwrap();
    write(&dir.path().join(r"App\History"), 4096);
    let rules = rules(&format!(
        "{}{}",
        option(
            "vacuum",
            r#"<action command="sqlite.vacuum" search="file" path="%LocalAppData%\App\History"/>"#,
        ),
        option(
            "prefs",
            r#"<action command="process.terminate" search="file" path="%LocalAppData%\App\Prefs"/>"#,
        )
    ));
    let report = scan(&rules, dir.path());
    let by_id = |id: &str| {
        report
            .options
            .iter()
            .find(|o| o.option == OptionId::new(id))
            .unwrap()
    };
    let prefs = by_id("prefs");
    assert_eq!(
        prefs.status,
        OptionStatus::Unsupported {
            commands: vec!["process.terminate".to_owned()]
        }
    );
    let vacuum = by_id("vacuum");
    assert_eq!(vacuum.items.len(), 1);
    assert_eq!(
        vacuum.items[0].operation,
        Operation::Modify {
            command: "sqlite.vacuum".to_owned()
        }
    );
    assert_eq!(vacuum.bytes.0, 0);
    assert_eq!(vacuum.files, 1);
}

#[test]
fn registry_actions_report_existing_entries_only() {
    let dir = TempDir::new().unwrap();
    let rules = rules(&option(
        "mru",
        r#"<action command="winreg" path="HKCU\Software\Demo\MRU"/>
           <action command="winreg" path="HKCU\Software\Demo" name="Last"/>
           <action command="winreg" path="HKCU\Software\Missing"/>"#,
    ));
    let registry = MemoryRegistry::default()
        .with_key(r"HKEY_CURRENT_USER\Software\Demo\MRU")
        .with_value(r"HKCU\Software\Demo", "Last", "file.txt");
    let report = scan_with(&rules, dir.path(), registry);
    let kinds: Vec<_> = report.options[0].items.iter().map(|i| i.kind).collect();
    assert_eq!(kinds, vec![ItemKind::RegistryKey, ItemKind::RegistryValue]);
    assert_eq!(report.options[0].bytes.0, 0);
    assert_eq!(report.issues, Vec::new());
}

#[test]
fn deep_search_only_walks_supplied_roots() {
    let dir = cache_tree();
    let rules = rules(&option(
        "deep",
        r#"<action command="delete" search="deep" regex="\.tmp$"/>"#,
    ));
    let scanner = Scanner::new(&rules, env(dir.path()), Box::new(MemoryRegistry::default()));
    let none = scanner.scan(&ScanRequest::default(), None, &CancelToken::new());
    assert_eq!(none.options[0].files, 0);
    let request = ScanRequest {
        deep_roots: vec![dir.path().to_path_buf()],
        ..ScanRequest::default()
    };
    let some = scanner.scan(&request, None, &CancelToken::new());
    assert_eq!(some.options[0].files, 2);
}

#[test]
fn selection_limits_the_scan_and_events_bracket_each_option() {
    let dir = cache_tree();
    let rules = rules(&format!(
        "{}{}",
        option(
            "a",
            r#"<action command="delete" search="file" path="%LocalAppData%\App\Cache\a.tmp"/>"#,
        ),
        option(
            "b",
            r#"<action command="delete" search="walk.files" path="%LocalAppData%\App\Cache"/>"#,
        )
    ));
    let request = ScanRequest {
        selection: Selection::Only(vec![OptionRef {
            cleaner: CleanerId::new("demo"),
            option: Some(OptionId::new("b")),
        }]),
        ..ScanRequest::default()
    };
    let (sender, receiver) = crossbeam_channel::unbounded();
    let report = Scanner::new(&rules, env(dir.path()), Box::new(MemoryRegistry::default())).scan(
        &request,
        Some(&sender),
        &CancelToken::new(),
    );
    drop(sender);
    assert_eq!(report.options.len(), 1);
    assert_eq!(report.options[0].option, OptionId::new("b"));
    let events: Vec<ScanEvent> = receiver.iter().collect();
    assert_eq!(events.len(), 3);
    assert!(matches!(events[0], ScanEvent::OptionStarted { .. }));
    assert!(matches!(
        events[1],
        ScanEvent::OptionFinished { files: 3, .. }
    ));
    assert!(matches!(
        events[2],
        ScanEvent::Finished { cancelled: false }
    ));
}

#[test]
fn cancellation_stops_promptly() {
    let dir = TempDir::new().unwrap();
    for folder in 0..40 {
        for file in 0..250 {
            write(&dir.path().join(format!(r"Big\{folder}\{file}.tmp")), 1);
        }
    }
    let rules = rules(&option(
        "big",
        r#"<action command="delete" search="walk.all" path="%LocalAppData%\Big"/>"#,
    ));
    let scanner = Scanner::new(&rules, env(dir.path()), Box::new(MemoryRegistry::default()));
    let cancel = CancelToken::new();
    let (sender, receiver) = crossbeam_channel::unbounded();
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| scanner.scan(&ScanRequest::default(), Some(&sender), &cancel));
        // Wait until the option has started, then cancel.
        let started = receiver.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(matches!(started, ScanEvent::OptionStarted { .. }));
        let at = Instant::now();
        cancel.cancel();
        let report = handle.join().unwrap();
        assert!(
            at.elapsed() < Duration::from_millis(200),
            "took {:?}",
            at.elapsed()
        );
        assert!(report.cancelled);
        assert_eq!(report.options.len(), 0);
    });
}

#[test]
fn cancelled_before_start_lists_nothing() {
    let dir = cache_tree();
    let rules = rules(&option(
        "cache",
        r#"<action command="delete" search="walk.all" path="%LocalAppData%\App\Cache"/>"#,
    ));
    let cancel = CancelToken::new();
    cancel.cancel();
    let report = Scanner::new(&rules, env(dir.path()), Box::new(MemoryRegistry::default())).scan(
        &ScanRequest::default(),
        None,
        &cancel,
    );
    assert!(report.cancelled);
    assert_eq!(report.options.len(), 0);
}

#[cfg(windows)]
#[test]
fn junctions_are_listed_but_never_followed() {
    let dir = cache_tree();
    let outside = TempDir::new().unwrap();
    write(&outside.path().join("precious.txt"), 1000);
    let link = dir.path().join(r"App\Cache\link");
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(outside.path())
        .status()
        .unwrap();
    assert!(status.success());
    let rules = rules(&option(
        "cache",
        r#"<action command="delete" search="walk.all" path="%LocalAppData%\App\Cache"/>"#,
    ));
    let report = scan(&rules, dir.path());
    let cache = &report.options[0];
    assert_eq!(
        cache.bytes.0, 175,
        "nothing behind the junction is measured"
    );
    let link_item = cache
        .items
        .iter()
        .find(|item| item.target == Target::Path { path: link.clone() })
        .unwrap();
    assert_eq!(link_item.kind, ItemKind::Link);
    assert_eq!(link_item.bytes, 0);
    assert!(
        !paths(&report, 0)
            .iter()
            .any(|p| p.ends_with("precious.txt"))
    );
}

/// Denies the current user access to a folder; restores it on drop.
#[cfg(windows)]
struct Denied(PathBuf);

#[cfg(windows)]
impl Denied {
    fn new(path: &Path) -> Self {
        let user = std::env::var("USERNAME").unwrap();
        let status = std::process::Command::new("icacls")
            .arg(path)
            .args(["/deny", &format!("{user}:(OI)(CI)(RX)")])
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success());
        Self(path.to_path_buf())
    }
}

#[cfg(windows)]
impl Drop for Denied {
    fn drop(&mut self) {
        let user = std::env::var("USERNAME").unwrap_or_default();
        let _ = std::process::Command::new("icacls")
            .arg(&self.0)
            .args(["/remove:d", &user])
            .stdout(std::process::Stdio::null())
            .status();
    }
}

#[cfg(windows)]
#[test]
fn unreadable_folders_are_reported_and_the_scan_continues() {
    let dir = cache_tree();
    let locked = dir.path().join(r"App\Cache\locked");
    write(&locked.join("secret.tmp"), 7);
    let _guard = Denied::new(&locked);
    let rules = rules(&option(
        "cache",
        r#"<action command="delete" search="walk.files" path="%LocalAppData%\App\Cache"/>"#,
    ));
    let report = scan(&rules, dir.path());
    assert_eq!(report.options[0].files, 3);
    assert_eq!(report.issues.len(), 1, "{:?}", report.issues);
}

#[test]
fn presence_stops_at_the_first_item_and_measures_nothing() {
    let dir = cache_tree();
    let present_rules = rules(&option(
        "cache",
        r#"<action command="delete" search="walk.all" path="%LocalAppData%\App\Cache"/>"#,
    ));
    let scanner = Scanner::new(
        &present_rules,
        env(dir.path()),
        Box::new(MemoryRegistry::default()),
    );
    let found = scanner.present(&CancelToken::new());
    assert!(found.contains(&CleanerId::new("demo")));
    assert!(dir.path().join(r"App\Cache\a.tmp").exists());

    let absent_rules = rules(&option(
        "cache",
        r#"<action command="delete" search="walk.all" path="%LocalAppData%\Missing\Cache"/>"#,
    ));
    let scanner = Scanner::new(
        &absent_rules,
        env(dir.path()),
        Box::new(MemoryRegistry::default()),
    );
    assert!(scanner.present(&CancelToken::new()).is_empty());
}

#[test]
fn deep_options_share_one_walk_and_keep_rule_order() {
    let dir = cache_tree();
    write(&dir.path().join(r"Docs\notes.bak"), 7);
    let body = [
        option(
            "tmp",
            r#"<action command="delete" search="deep" regex="\.tmp$"/>"#,
        ),
        option(
            "cache",
            r#"<action command="delete" search="walk.all" path="%LocalAppData%\App\Cache"/>"#,
        ),
        option(
            "backup",
            r#"<action command="delete" search="deep" regex="\.bak$"/>"#,
        ),
    ]
    .concat();
    let rules = rules(&body);
    let scanner = Scanner::new(&rules, env(dir.path()), Box::new(MemoryRegistry::default()));
    let request = ScanRequest {
        deep_roots: vec![dir.path().to_path_buf()],
        ..ScanRequest::default()
    };
    let report = scanner.scan(&request, None, &CancelToken::new());

    let ids: Vec<&str> = report.options.iter().map(|o| o.option.as_str()).collect();
    assert_eq!(ids, ["tmp", "cache", "backup"]);
    assert_eq!(report.options[0].files, 2);
    assert_eq!(report.options[2].files, 1);
    assert_eq!(report.options[2].bytes.0, 7);
}

#[test]
fn walks_inside_a_deep_root_share_their_listing_with_deep_searches() {
    let dir = cache_tree();
    write(&dir.path().join(r"Docs\old.tmp"), 9);
    let deep = option(
        "tmp",
        r#"<action command="delete" search="deep" regex="\.tmp$"/>"#,
    );
    let walk = option(
        "cache",
        r#"<action command="delete" search="walk.all" path="%LocalAppData%\App\Cache"/>"#,
    );
    // A second option walking the same folder reads the same listing.
    let files = option(
        "files",
        r#"<action command="delete" search="walk.files" path="%LocalAppData%\App\Cache"/>"#,
    );
    let request = ScanRequest {
        deep_roots: vec![dir.path().to_path_buf()],
        ..ScanRequest::default()
    };
    let paths = |report: &ScanReport, id: &str| -> Vec<String> {
        let option = report
            .options
            .iter()
            .find(|o| o.option.as_str() == id)
            .unwrap();
        let mut paths: Vec<String> = option
            .items
            .iter()
            .map(|item| match &item.target {
                Target::Path { path } => path.display().to_string(),
                other => panic!("unexpected target {other:?}"),
            })
            .collect();
        paths.sort();
        paths
    };

    let alone = rules(&deep);
    let alone = Scanner::new(&alone, env(dir.path()), Box::new(MemoryRegistry::default())).scan(
        &request,
        None,
        &CancelToken::new(),
    );
    let together = rules(&[deep.clone(), walk, files].concat());
    let together = Scanner::new(
        &together,
        env(dir.path()),
        Box::new(MemoryRegistry::default()),
    )
    .scan(&request, None, &CancelToken::new());

    assert_eq!(paths(&together, "tmp"), paths(&alone, "tmp"));
    assert_eq!(
        paths(&alone, "tmp").len(),
        3,
        "two in the cache, one in Docs"
    );
    assert_eq!(
        together.options[1].items.len(),
        4,
        "three files and the sub folder"
    );
    assert_eq!(together.options[2].items.len(), 3, "files only");
}

#[test]
fn deep_searches_count_as_present_without_walking() {
    let dir = cache_tree();
    let rules = rules(&option(
        "tmp",
        r#"<action command="delete" search="deep" regex="\.tmp$"/>"#,
    ));
    let scanner = Scanner::new(&rules, env(dir.path()), Box::new(MemoryRegistry::default()));
    assert!(
        scanner
            .present(&CancelToken::new())
            .contains(&CleanerId::new("demo"))
    );
}

/// Volumes that open nothing, but only once the gate opens (or after ten seconds).
#[derive(Debug, Default)]
struct GatedVolumes(Arc<(Mutex<bool>, Condvar)>);

impl NtfsVolumes for GatedVolumes {
    fn open(&self, _letter: char) -> io::Result<Option<Box<dyn NtfsVolume>>> {
        let (open, changed) = &*self.0;
        let guard = open.lock().unwrap();
        drop(
            changed
                .wait_timeout_while(guard, Duration::from_secs(10), |open| !*open)
                .unwrap(),
        );
        Ok(None)
    }
}

#[test]
fn options_that_walk_nothing_scan_while_the_volume_is_indexed() {
    let dir = TempDir::new().unwrap();
    write(&dir.path().join("Glob").join("a.tmp"), 3);
    write(&dir.path().join("Walk").join("b.tmp"), 5);
    let rules = rules(&format!(
        "{}{}",
        option(
            "glob",
            r#"<action command="delete" search="glob" path="%LocalAppData%\Glob\*.tmp"/>"#
        ),
        option(
            "walk",
            r#"<action command="delete" search="walk.all" path="%LocalAppData%\Walk"/>"#
        ),
    ));
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let scanner = Scanner::new(&rules, env(dir.path()), Box::new(MemoryRegistry::default()))
        .with_volumes(Box::new(GatedVolumes(Arc::clone(&gate))));
    let (sender, receiver) = crossbeam_channel::unbounded();
    let events: Vec<ScanEvent> = std::thread::scope(|scope| {
        let worker = scope
            .spawn(|| scanner.scan(&ScanRequest::default(), Some(&sender), &CancelToken::new()));
        let mut events = Vec::new();
        for event in &receiver {
            if matches!(&event, ScanEvent::OptionStarted { option, .. } if option.as_str() == "glob")
            {
                *gate.0.lock().unwrap() = true;
                gate.1.notify_all();
            }
            let last = matches!(event, ScanEvent::Finished { .. });
            events.push(event);
            if last {
                break;
            }
        }
        worker.join().unwrap();
        events
    });
    let position = |wanted: &dyn Fn(&ScanEvent) -> bool| {
        events
            .iter()
            .position(wanted)
            .unwrap_or_else(|| panic!("missing event in {events:?}"))
    };
    let started = |id: &'static str| move |event: &ScanEvent| matches!(event, ScanEvent::OptionStarted { option, .. } if option.as_str() == id);
    let indexing = position(&|event| matches!(event, ScanEvent::VolumeIndexing { .. }));
    let indexed = position(&|event| matches!(event, ScanEvent::VolumeIndexed { .. }));
    let glob = position(&started("glob"));
    let walk = position(&started("walk"));
    assert!(indexing < indexed);
    assert!(
        glob < indexed,
        "the glob option starts while indexing: {events:?}"
    );
    assert!(
        walk > indexed,
        "the walk option waits for the index: {events:?}"
    );
}
