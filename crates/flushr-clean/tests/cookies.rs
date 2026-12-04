//! Cookie cleaning against real SQLite databases created inside temporary
//! folders owned by each test.

// Test helpers outside `#[test]` functions fail loudly on purpose.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use flushr_clean::{
    DeletionPlan, FailReason, FlushReport, Flusher, MemoryRegistryEditor, Mode, OptionResult,
    ProtectedPaths, SkipReason, cookie_hosts,
};
use flushr_core::cookies::KeepList;
use flushr_core::rules::RuleSet;
use flushr_scan::{CancelToken, Environment, MemoryRegistry, ScanRequest, Scanner, Selection};
use rusqlite::Connection;
use tempfile::TempDir;

const CHROMIUM: (&str, &str) = ("cookies", "host_key");
const FIREFOX: (&str, &str) = ("moz_cookies", "host");

fn rules(file: &str) -> RuleSet {
    let xml = format!(
        r#"<cleaner id="demo"><label>Demo</label><option id="cookies"><label>Cookies</label><description>Cookies</description><action command="cookie" search="file" path="%LocalAppData%\App\{file}"/></option></cleaner>"#
    );
    let (rules, report) = flushr_cleanerml::load([("demo.xml", xml.as_str())]);
    assert_eq!(report.issues, Vec::new(), "fixture must load cleanly");
    rules
}

fn database(path: &Path, (table, column): (&str, &str), hosts: &[&str]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let connection = Connection::open(path).unwrap();
    connection
        .execute_batch(&format!(
            "CREATE TABLE {table} ({column} TEXT, value BLOB);"
        ))
        .unwrap();
    for host in hosts {
        connection
            .execute(
                &format!("INSERT INTO {table} ({column}, value) VALUES (?1, zeroblob(4096))"),
                [host],
            )
            .unwrap();
    }
    connection.close().unwrap();
}

fn remaining(path: &Path, (table, column): (&str, &str)) -> BTreeSet<String> {
    let connection = Connection::open(path).unwrap();
    let mut statement = connection
        .prepare(&format!("SELECT {column} FROM {table}"))
        .unwrap();
    statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn flush(root: &Path, file: &str, keep: Result<KeepList, String>, mode: Mode) -> FlushReport {
    let rules = rules(file);
    let env = Environment::from_pairs([("LOCALAPPDATA", root.to_string_lossy().as_ref())]);
    let report = Scanner::new(&rules, env, Box::new(MemoryRegistry::default())).scan(
        &ScanRequest::default(),
        None,
        &CancelToken::new(),
    );
    let plan = DeletionPlan::build(
        &report,
        &Selection::All,
        &ProtectedPaths::new(),
        &BTreeMap::new(),
    );
    let protected = ProtectedPaths::new();
    let registry = MemoryRegistryEditor::default();
    Flusher::new(&protected, &registry)
        .with_keep_list(keep)
        .execute(&plan, &BTreeMap::new(), mode, None, &CancelToken::new())
}

fn only(report: &FlushReport) -> &OptionResult {
    assert_eq!(report.options.len(), 1);
    &report.options[0]
}

fn keep(domains: &[&str]) -> KeepList {
    KeepList::from_domains(domains.iter().copied()).unwrap()
}

#[test]
fn unreadable_keep_list_fails_safe() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(r"App\Cookies");
    database(&path, CHROMIUM, &["ads.example"]);
    let before = fs::read(&path).unwrap();

    let report = flush(
        dir.path(),
        "Cookies",
        Err("bad JSON".to_owned()),
        Mode::Execute,
    );

    let result = only(&report);
    assert_eq!(result.deleted, 0);
    assert_eq!(
        result.failed[0].reason,
        FailReason::KeepListUnreadable {
            message: "bad JSON".to_owned()
        }
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn empty_keep_list_deletes_the_database_and_its_side_files() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(r"App\Cookies");
    database(&path, CHROMIUM, &["ads.example"]);
    fs::write(dir.path().join(r"App\Cookies-wal"), [0u8; 100]).unwrap();
    fs::write(dir.path().join(r"App\Cookies-shm"), [0u8; 50]).unwrap();
    let size = fs::metadata(&path).unwrap().len();

    let report = flush(dir.path(), "Cookies", Ok(keep(&[])), Mode::Execute);

    assert_eq!(only(&report).freed.0, size + 150);
    for name in ["Cookies", "Cookies-wal", "Cookies-shm"] {
        assert!(
            !dir.path().join("App").join(name).exists(),
            "{name} remains"
        );
    }
}

#[test]
fn only_hosts_not_kept_are_removed_from_chromium_databases() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(r"App\Cookies");
    database(
        &path,
        CHROMIUM,
        &[
            ".github.com",
            "api.github.com",
            "ads.example",
            "ads.example",
        ],
    );
    let before = fs::metadata(&path).unwrap().len();

    let report = flush(
        dir.path(),
        "Cookies",
        Ok(keep(&["github.com"])),
        Mode::Execute,
    );

    let result = only(&report);
    assert_eq!(result.failed.len(), 0);
    assert_eq!(result.deleted, 1);
    let after = fs::metadata(&path).unwrap().len();
    assert_eq!(result.freed.0, before - after);
    assert!(after < before);
    assert_eq!(
        remaining(&path, CHROMIUM),
        BTreeSet::from([".github.com".to_owned(), "api.github.com".to_owned()])
    );
}

#[test]
fn firefox_databases_are_cleaned_the_same_way() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(r"App\cookies.sqlite");
    database(&path, FIREFOX, &["mozilla.org", "tracker.example"]);

    let report = flush(
        dir.path(),
        "cookies.sqlite",
        Ok(keep(&["mozilla.org"])),
        Mode::Execute,
    );

    assert_eq!(only(&report).failed.len(), 0);
    assert_eq!(
        remaining(&path, FIREFOX),
        BTreeSet::from(["mozilla.org".to_owned()])
    );
}

#[test]
fn unknown_databases_are_left_alone() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(r"App\Cookies");
    database(&path, ("other", "name"), &["ads.example"]);
    let before = fs::read(&path).unwrap();

    let report = flush(
        dir.path(),
        "Cookies",
        Ok(keep(&["github.com"])),
        Mode::Execute,
    );

    assert_eq!(
        only(&report).skipped[0].reason,
        SkipReason::NotCookieDatabase
    );
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn dry_run_estimates_from_the_share_of_rows_removed() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join(r"App\Cookies");
    database(
        &path,
        CHROMIUM,
        &["github.com", "a.example", "b.example", "c.example"],
    );
    let before = fs::read(&path).unwrap();

    let report = flush(
        dir.path(),
        "Cookies",
        Ok(keep(&["github.com"])),
        Mode::DryRun,
    );

    assert!(report.dry_run);
    assert_eq!(only(&report).freed.0, before.len() as u64 * 3 / 4);
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn cookie_hosts_are_listed_normalized() {
    let dir = TempDir::new().unwrap();
    let chromium = dir.path().join("Cookies");
    let firefox = dir.path().join("cookies.sqlite");
    let broken = dir.path().join("broken");
    database(&chromium, CHROMIUM, &[".GitHub.com", "ads.example"]);
    database(&firefox, FIREFOX, &["github.com", "mozilla.org"]);
    fs::write(&broken, "not a database").unwrap();

    let hosts = cookie_hosts([chromium.as_path(), firefox.as_path(), broken.as_path()]);

    assert_eq!(
        hosts.hosts,
        BTreeSet::from([
            "ads.example".to_owned(),
            "github.com".to_owned(),
            "mozilla.org".to_owned()
        ])
    );
    assert_eq!(hosts.errors.len(), 1);
}
