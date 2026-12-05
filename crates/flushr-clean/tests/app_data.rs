//! App-data commands (JSON, INI, XCU and SQLite row cleaners) against fixture
//! files created inside a temporary folder owned by each test.

// Test helpers fail loudly on purpose.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use flushr_clean::{
    DeletionPlan, FlushReport, Flusher, MemoryRegistryEditor, Mode, OptionResult, ProtectedPaths,
    SkipReason,
};
use flushr_core::rules::RuleSet;
use flushr_scan::{
    CancelToken, Environment, MemoryRegistry, ScanReport, ScanRequest, Scanner, Selection,
};
use rusqlite::Connection;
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

fn action(command: &str, file: &str, extra: &str) -> String {
    format!(r#"<action command="{command}" search="file" path="%LocalAppData%\{file}" {extra}/>"#)
}

fn scan(rules: &RuleSet, root: &Path) -> ScanReport {
    let env = Environment::from_pairs([("LOCALAPPDATA", root.to_string_lossy().as_ref())]);
    Scanner::new(rules, env, Box::new(MemoryRegistry::default())).scan(
        &ScanRequest::default(),
        None,
        &CancelToken::new(),
    )
}

fn flush(rules: &RuleSet, root: &Path, mode: Mode) -> FlushReport {
    let report = scan(rules, root);
    let plan = DeletionPlan::build(
        &report,
        &Selection::All,
        &ProtectedPaths::new(),
        &BTreeMap::new(),
    );
    let protected = ProtectedPaths::new();
    let registry = MemoryRegistryEditor::default();
    Flusher::new(&protected, &registry).execute(
        &plan,
        &BTreeMap::new(),
        mode,
        None,
        &CancelToken::new(),
    )
}

fn only(report: &FlushReport) -> &OptionResult {
    assert_eq!(report.options.len(), 1, "one option expected: {report:?}");
    &report.options[0]
}

fn skipped(report: &FlushReport) -> Vec<SkipReason> {
    only(report)
        .skipped
        .iter()
        .map(|note| note.reason.clone())
        .collect()
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

// ---------------------------------------------------------------- JSON

#[test]
fn json_keys_are_removed_by_address() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("App").join("Preferences");
    put(
        &file,
        r#"{"net":{"http_server_properties":{"servers":[1],"version":5}},"a":1}"#,
    );
    let rules = rules(&option(
        "prefs",
        &action(
            "json",
            r"App\Preferences",
            r#"address="net/http_server_properties/servers""#,
        ),
    ));

    let report = flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        r#"{"net":{"http_server_properties":{"version":5}},"a":1}"#
    );
    assert_eq!(only(&report).deleted, 1);
    assert_eq!(only(&report).failed.len(), 0);
}

#[test]
fn json_wildcards_match_every_key_and_keep_the_bom() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("App").join("Local State");
    put(
        &file,
        "\u{feff}{\"profile\":{\"info_cache\":{\"Default\":{\"gaia_name\":\"A\",\"n\":1},\"Profile 1\":{\"gaia_name\":\"B\"}}}}",
    );
    let rules = rules(&option(
        "state",
        &action(
            "json",
            r"App\Local State",
            r#"address="profile/info_cache/*/gaia_name""#,
        ),
    ));

    flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "\u{feff}{\"profile\":{\"info_cache\":{\"Default\":{\"n\":1},\"Profile 1\":{}}}}"
    );
}

#[test]
fn invalid_json_is_left_alone() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("App").join("Preferences");
    put(&file, "{not json");
    let rules = rules(&option(
        "prefs",
        &action("json", r"App\Preferences", r#"address="a""#),
    ));

    let report = flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(skipped(&report), vec![SkipReason::Unrecognized]);
    assert_eq!(fs::read_to_string(&file).unwrap(), "{not json");
}

#[test]
fn nothing_matched_means_nothing_rewritten() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("App").join("Preferences");
    // Spacing that a rewrite would normalise proves the file was not touched.
    put(&file, "{ \"a\" : 1 }");
    let rules = rules(&option(
        "prefs",
        &action("json", r"App\Preferences", r#"address="b/c""#),
    ));

    let report = flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(fs::read_to_string(&file).unwrap(), "{ \"a\" : 1 }");
    assert_eq!(only(&report).freed.0, 0);
}

#[test]
fn dry_run_edits_nothing() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("App").join("Preferences");
    let text = r#"{"a":{"b":1},"c":2}"#;
    put(&file, text);
    let rules = rules(&option(
        "prefs",
        &action("json", r"App\Preferences", r#"address="a""#),
    ));

    let report = flush(&rules, dir.path(), Mode::DryRun);

    assert!(report.dry_run);
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    assert_eq!(only(&report).freed.0, 0);
}

#[test]
fn two_edits_of_one_file_are_both_planned() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("App").join("Preferences");
    put(&file, r#"{"a":1,"b":2,"c":3}"#);
    let actions = format!(
        "{}{}",
        action("json", r"App\Preferences", r#"address="a""#),
        action("json", r"App\Preferences", r#"address="b""#)
    );
    let rules = rules(&option("prefs", &actions));

    assert_eq!(scan(&rules, dir.path()).options[0].items.len(), 2);
    flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(fs::read_to_string(&file).unwrap(), r#"{"c":3}"#);
}

// ---------------------------------------------------------------- INI

const VLC: &str = "[General]\r\nfiledialog-path=C:/Videos\r\nkeep=1\r\n\r\n[RecentsMRL]\r\nlist=a, b\r\ntimes=0, 0\r\n\r\n[OpenDialog]\r\nnetMRL=http://x\r\n";

#[test]
fn ini_parameters_and_sections_are_removed() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("vlc").join("vlc-qt-interface.ini");
    put(&file, VLC);
    let actions = format!(
        "{}{}",
        action(
            "ini",
            r"vlc\vlc-qt-interface.ini",
            r#"section="General" parameter="filedialog-path""#
        ),
        action(
            "ini",
            r"vlc\vlc-qt-interface.ini",
            r#"section="RecentsMRL""#
        )
    );
    let rules = rules(&option("mru", &actions));

    flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "[General]\r\nkeep=1\r\n\r\n[OpenDialog]\r\nnetMRL=http://x\r\n"
    );
}

// ---------------------------------------------------------------- XCU

#[test]
fn libreoffice_history_is_removed_and_the_rest_kept() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("LO").join("registrymodifications.xcu");
    let text = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<oor:items xmlns:oor=\"http://openoffice.org/2001/registry\">\n",
        "<item oor:path=\"/org.openoffice.Office.Histories/Histories/org.openoffice.Office.Histories:HistoryInfo['PickList']\"><prop oor:name=\"x\"><value>1</value></prop></item>\n",
        "<item oor:path=\"/org.openoffice.Office.Common/Misc\"><prop oor:name=\"y\"><value>2</value></prop></item>\n",
        "</oor:items>\n"
    );
    put(&file, text);
    let rules = rules(&option(
        "history",
        &action(
            "office_registrymodifications",
            r"LO\registrymodifications.xcu",
            "",
        ),
    ));

    flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<oor:items xmlns:oor=\"http://openoffice.org/2001/registry\">\n",
            "<item oor:path=\"/org.openoffice.Office.Common/Misc\"><prop oor:name=\"y\"><value>2</value></prop></item>\n",
            "</oor:items>\n"
        )
    );
}

#[test]
fn xcu_with_a_document_type_is_left_alone() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("LO").join("registrymodifications.xcu");
    let text = "<?xml version=\"1.0\"?>\n<!DOCTYPE x [<!ENTITY e \"y\">]>\n<oor:items xmlns:oor=\"o\"><item oor:path=\"/org.openoffice.Office.Histories/Histories/a\"/></oor:items>\n";
    put(&file, text);
    let rules = rules(&option(
        "history",
        &action(
            "office_registrymodifications",
            r"LO\registrymodifications.xcu",
            "",
        ),
    ));

    let report = flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(skipped(&report), vec![SkipReason::Unrecognized]);
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
}

// ---------------------------------------------------------------- SQLite

fn db(path: &Path, sql: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let connection = Connection::open(path).unwrap();
    connection.execute_batch(sql).unwrap();
}

fn strings(path: &Path, sql: &str) -> Vec<String> {
    let connection = Connection::open(path).unwrap();
    let mut statement = connection.prepare(sql).unwrap();
    statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn numbers(path: &Path, sql: &str) -> Vec<i64> {
    let connection = Connection::open(path).unwrap();
    let mut statement = connection.prepare(sql).unwrap();
    statement
        .query_map([], |row| row.get::<_, i64>(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn chrome_history_keeps_bookmarked_urls() {
    let dir = TempDir::new().unwrap();
    let profile = dir.path().join("Chrome").join("Default");
    let history = profile.join("History");
    db(
        &history,
        "CREATE TABLE urls(id INTEGER PRIMARY KEY, url TEXT, visit_count INTEGER, typed_count INTEGER, last_visit_time INTEGER);
         INSERT INTO urls VALUES (1, 'https://kept.example/', 5, 1, 99), (2, 'https://gone.example/', 3, 0, 98);
         CREATE TABLE visits(id INTEGER PRIMARY KEY, url INTEGER);
         INSERT INTO visits VALUES (1, 1), (2, 2);",
    );
    put(
        &profile.join("Bookmarks"),
        r#"{"roots":{"bookmark_bar":{"type":"folder","children":[{"type":"url","url":"https://kept.example/"}]}}}"#,
    );
    let rules = rules(&option(
        "history",
        &action("chrome.history", r"Chrome\Default\History", ""),
    ));

    let report = flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(only(&report).failed.len(), 0, "{report:?}");
    assert_eq!(
        strings(&history, "SELECT url FROM urls"),
        vec!["https://kept.example/"]
    );
    assert_eq!(numbers(&history, "SELECT visit_count FROM urls"), vec![0]);
    assert_eq!(numbers(&history, "SELECT count(*) FROM visits"), vec![0]);
}

#[test]
fn chrome_keywords_keep_built_in_engines() {
    let dir = TempDir::new().unwrap();
    let web_data = dir.path().join("Chrome").join("Web Data");
    db(
        &web_data,
        "CREATE TABLE keywords(id INTEGER PRIMARY KEY, keyword TEXT, date_created INTEGER, usage_count INTEGER);
         INSERT INTO keywords VALUES (1, 'google.com', 0, 7), (2, 'mine', 123, 4);
         CREATE TABLE autofill(name TEXT, value TEXT);
         INSERT INTO autofill VALUES ('email', 'a@b.c');",
    );
    let actions = format!(
        "{}{}",
        action("chrome.keywords", r"Chrome\Web Data", ""),
        action("chrome.autofill", r"Chrome\Web Data", "")
    );
    let rules = rules(&option("forms", &actions));

    flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(
        strings(&web_data, "SELECT keyword FROM keywords"),
        vec!["google.com"]
    );
    assert_eq!(
        numbers(&web_data, "SELECT usage_count FROM keywords"),
        vec![0]
    );
    assert_eq!(numbers(&web_data, "SELECT count(*) FROM autofill"), vec![0]);
}

#[test]
fn chrome_databases_keep_extension_origins() {
    let dir = TempDir::new().unwrap();
    let file = dir
        .path()
        .join("Chrome")
        .join("databases")
        .join("Databases.db");
    db(
        &file,
        "CREATE TABLE Databases(id INTEGER PRIMARY KEY, origin TEXT);
         INSERT INTO Databases VALUES (1, 'chrome-extension_abc_0'), (2, 'https_site.example_0');",
    );
    let rules = rules(&option(
        "databases",
        &action("chrome.databases_db", r"Chrome\databases\Databases.db", ""),
    ));

    flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(
        strings(&file, "SELECT origin FROM Databases"),
        vec!["chrome-extension_abc_0"]
    );
}

#[test]
fn firefox_history_keeps_bookmarked_places() {
    let dir = TempDir::new().unwrap();
    let places = dir.path().join("Firefox").join("places.sqlite");
    db(
        &places,
        "CREATE TABLE moz_places(id INTEGER PRIMARY KEY, url TEXT, visit_count INTEGER, frecency INTEGER, last_visit_date INTEGER);
         INSERT INTO moz_places VALUES (1, 'https://kept.example/', 9, 100, 5), (2, 'https://gone.example/', 2, 50, 4);
         CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY, fk INTEGER);
         INSERT INTO moz_bookmarks VALUES (1, 1);
         CREATE TABLE moz_historyvisits(id INTEGER PRIMARY KEY, place_id INTEGER);
         INSERT INTO moz_historyvisits VALUES (1, 1), (2, 2);",
    );
    let rules = rules(&option(
        "history",
        &action("mozilla.url.history", r"Firefox\places.sqlite", ""),
    ));

    let report = flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(only(&report).failed.len(), 0, "{report:?}");
    assert_eq!(
        strings(&places, "SELECT url FROM moz_places"),
        vec!["https://kept.example/"]
    );
    assert_eq!(
        numbers(&places, "SELECT visit_count FROM moz_places"),
        vec![0]
    );
    assert_eq!(
        numbers(&places, "SELECT count(*) FROM moz_historyvisits"),
        vec![0]
    );
}

#[test]
fn databases_without_the_expected_table_are_left_alone() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("Chrome").join("History");
    db(
        &file,
        "CREATE TABLE other(id INTEGER); INSERT INTO other VALUES (1);",
    );
    let rules = rules(&option(
        "history",
        &action("chrome.history", r"Chrome\History", ""),
    ));

    let report = flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(skipped(&report), vec![SkipReason::Unrecognized]);
    assert_eq!(numbers(&file, "SELECT count(*) FROM other"), vec![1]);
}

#[test]
fn chrome_favicons_follow_the_history() {
    let dir = TempDir::new().unwrap();
    let history = dir.path().join("Chrome").join("History");
    let favicons = dir.path().join("Chrome").join("Favicons");
    db(
        &history,
        "CREATE TABLE urls(id INTEGER PRIMARY KEY, url TEXT);
         INSERT INTO urls VALUES (1, 'https://kept.example/');",
    );
    db(
        &favicons,
        "CREATE TABLE icon_mapping(id INTEGER PRIMARY KEY, page_url TEXT, icon_id INTEGER);
         INSERT INTO icon_mapping VALUES (1, 'https://kept.example/', 10), (2, 'https://gone.example/', 20);
         CREATE TABLE favicon_bitmaps(id INTEGER PRIMARY KEY, icon_id INTEGER);
         INSERT INTO favicon_bitmaps VALUES (1, 10), (2, 20);
         CREATE TABLE favicons(id INTEGER PRIMARY KEY, url TEXT);
         INSERT INTO favicons VALUES (10, 'https://kept.example/i.ico'), (20, 'https://gone.example/i.ico');",
    );
    let rules = rules(&option(
        "favicons",
        &action("chrome.favicons", r"Chrome\Favicons", ""),
    ));

    let report = flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(only(&report).failed.len(), 0, "{report:?}");
    assert_eq!(
        strings(&favicons, "SELECT page_url FROM icon_mapping"),
        vec!["https://kept.example/"]
    );
    assert_eq!(
        numbers(&favicons, "SELECT icon_id FROM favicon_bitmaps"),
        vec![10]
    );
    assert_eq!(numbers(&favicons, "SELECT id FROM favicons"), vec![10]);
}

#[test]
fn firefox_favicons_keep_bookmarked_icons() {
    let dir = TempDir::new().unwrap();
    let places = dir.path().join("Firefox").join("places.sqlite");
    let favicons = dir.path().join("Firefox").join("favicons.sqlite");
    db(
        &places,
        "CREATE TABLE moz_places(id INTEGER PRIMARY KEY, url TEXT);
         INSERT INTO moz_places VALUES (1, 'https://kept.example/page'), (2, 'https://gone.example/');
         CREATE TABLE moz_bookmarks(id INTEGER PRIMARY KEY, fk INTEGER);
         INSERT INTO moz_bookmarks VALUES (1, 1);",
    );
    db(
        &favicons,
        "CREATE TABLE moz_icons(id INTEGER PRIMARY KEY, icon_url TEXT);
         INSERT INTO moz_icons VALUES (1, 'https://kept.example/favicon.ico'), (2, 'https://gone.example/favicon.ico');
         CREATE TABLE moz_pages_w_icons(id INTEGER PRIMARY KEY, page_url TEXT);
         INSERT INTO moz_pages_w_icons VALUES (1, 'https://kept.example/page'), (2, 'https://gone.example/');
         CREATE TABLE moz_icons_to_pages(page_id INTEGER, icon_id INTEGER);
         INSERT INTO moz_icons_to_pages VALUES (1, 1), (2, 2);",
    );
    let rules = rules(&option(
        "favicons",
        &action("mozilla.favicons", r"Firefox\favicons.sqlite", ""),
    ));

    let report = flush(&rules, dir.path(), Mode::Execute);

    assert_eq!(only(&report).failed.len(), 0, "{report:?}");
    assert_eq!(
        strings(&favicons, "SELECT page_url FROM moz_pages_w_icons"),
        vec!["https://kept.example/page"]
    );
    assert_eq!(
        numbers(&favicons, "SELECT page_id FROM moz_icons_to_pages"),
        vec![1]
    );
    assert_eq!(
        strings(&favicons, "SELECT icon_url FROM moz_icons"),
        vec!["https://kept.example/favicon.ico"]
    );
}
