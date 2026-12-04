//! `load()` against the shipped CleanerML rules.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use flushr_core::catalog::Category;
use flushr_core::rules::RuleSet;
use flushr_winapp2::{IssueReason, MAX_FILE_BYTES, load};

fn shipped() -> RuleSet {
    let (rules, report) = flushr_cleanerml::load_embedded();
    assert!(report.is_empty(), "{report:?}");
    rules
}

const FIXTURE: &str = "; Version: 261121
; A comment

[Chrome Extra Cache *]
LangSecRef=3029
FileKey1=%LocalAppData%\\Google\\Chrome\\User Data\\Default\\Extra|*.*|RECURSE

[Discord *]
LangSecRef=3021
FileKey1=%AppData%\\discord\\Cache|*.*|RECURSE

[Thorium Cache *]
Section=Thorium Web Browser
FileKey1=%LocalAppData%\\Thorium\\User Data\\Default\\Cache|*.*|RECURSE

[Thorium Cookies *]
Section=Thorium Web Browser
Warning=You will be signed out.
FileKey1=%LocalAppData%\\Thorium\\User Data\\Default|Cookies

[4Sync *]
LangSecRef=3021
FileKey1=%AppData%\\4Sync\\Logs|*.log

[7-Zip *]
LangSecRef=3024
RegKey1=HKCU\\Software\\7-Zip\\FM|FolderHistory

[Opera GX Cache *]
LangSecRef=3035
FileKey1=%LocalAppData%\\Opera Software\\Opera GX Stable\\Cache|*.*|RECURSE

[Some Game *]
Section=Games
FileKey1=%Documents%\\Some Game\\Logs|*.txt

[Broken *]
LangSecRef=3021
FileKey1=relative\\path|*.*
";

#[test]
fn groups_dedupes_and_isolates() {
    let community = load(FIXTURE, &shipped());
    assert_eq!(community.version.as_deref(), Some("261121"));

    let ids: Vec<&str> = community
        .rules
        .cleaners
        .iter()
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(
        ids,
        [
            "winapp2_4sync",
            "winapp2_7_zip",
            "winapp2_games",
            "winapp2_opera_gx",
            "winapp2_thorium_web_browser",
        ]
    );

    let skipped: Vec<(&str, &str)> = community
        .skipped
        .iter()
        .map(|s| (s.label.as_str(), s.cleaner.as_str()))
        .collect();
    assert_eq!(
        skipped,
        [("Google Chrome", "google_chrome"), ("Discord", "discord")]
    );

    let thorium = community
        .rules
        .cleaner("winapp2_thorium_web_browser")
        .unwrap();
    assert_eq!(thorium.label, "Thorium Web Browser");
    let options: Vec<&str> = thorium.options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(options, ["thorium_cache", "thorium_cookies"]);
    assert_eq!(
        thorium.options[1].warning.as_deref(),
        Some("You will be signed out.")
    );
    assert_eq!(
        thorium.description.as_deref(),
        Some(flushr_winapp2::DESCRIPTION)
    );

    let category = |id: &str| {
        community
            .categories
            .iter()
            .find(|(k, _)| k.as_str() == id)
            .map(|(_, c)| *c)
    };
    assert_eq!(
        category("winapp2_thorium_web_browser"),
        Some(Category::Browsers)
    );
    assert_eq!(category("winapp2_opera_gx"), Some(Category::Browsers));
    assert_eq!(category("winapp2_4sync"), Some(Category::Apps));
    assert_eq!(category("winapp2_games"), Some(Category::Media));

    assert_eq!(community.issues.len(), 1, "{:?}", community.issues);
    let issue = &community.issues[0];
    assert_eq!(issue.entry.as_deref(), Some("Broken *"));
    assert!(matches!(issue.reason, IssueReason::InvalidPath { .. }));
}

#[test]
fn duplicate_slugs_get_a_suffix() {
    let text = "[App One *]
LangSecRef=3021
FileKey1=%Temp%\\One|*.tmp

[App-One *]
LangSecRef=3021
FileKey1=%Temp%\\Two|*.tmp
";
    let community = load(text, &RuleSet::default());
    let ids: Vec<&str> = community
        .rules
        .cleaners
        .iter()
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(ids, ["winapp2_app_one", "winapp2_app_one_2"]);
}

#[test]
fn oversized_files_are_rejected_whole() {
    let text = " ".repeat(MAX_FILE_BYTES + 1);
    let community = load(&text, &RuleSet::default());
    assert!(community.rules.cleaners.is_empty());
    assert!(matches!(
        community.issues.as_slice(),
        [issue] if matches!(issue.reason, IssueReason::TooLarge { .. })
    ));
}

/// Loads the real file named by `FLUSHR_WINAPP2` and prints what it contributes.
#[test]
#[ignore = "needs FLUSHR_WINAPP2 pointing at a downloaded winapp2.ini"]
fn upstream_file() {
    let path = std::env::var("FLUSHR_WINAPP2").expect("FLUSHR_WINAPP2 not set");
    let text = std::fs::read_to_string(path).expect("readable UTF-8 file");
    let shipped = shipped();
    let start = std::time::Instant::now();
    let community = load(&text, &shipped);
    let elapsed = start.elapsed();
    let options: usize = community
        .rules
        .cleaners
        .iter()
        .map(|c| c.options.len())
        .sum();
    eprintln!(
        "version {:?}: {} sources, {} options, {} skipped, {} issues in {elapsed:?}",
        community.version,
        community.rules.cleaners.len(),
        options,
        community.skipped.len(),
        community.issues.len()
    );
    for issue in &community.issues {
        eprintln!("  winapp2.ini:{issue}");
    }
    assert!(!community.rules.cleaners.is_empty());
}
