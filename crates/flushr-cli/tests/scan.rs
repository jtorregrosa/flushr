//! `flushr scan` end to end. Read-only: it measures this machine and deletes nothing.

#![allow(clippy::expect_used)]

use std::process::Command;

fn flushr(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_flushr"))
        .args(args)
        .output()
        .expect("run flushr")
}

#[test]
fn json_output_has_options_total_and_issues() {
    let output = flushr(&["scan", "--json", "--cleaner", "windows_explorer"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    let options = json["options"].as_array().expect("options list");
    assert_ne!(options.len(), 0);
    assert!(options.iter().all(|o| o["cleaner"] == "windows_explorer"));
    assert!(json["total"]["bytes"].is_u64());
    assert!(json["issues"].is_array());
}

const WINAPP2: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/winapp2.ini");

#[test]
fn community_cleaners_can_be_scanned() {
    let output = flushr(&[
        "scan",
        "--json",
        "--winapp2",
        WINAPP2,
        "--cleaner",
        "winapp2_fixture_browser",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    let options = json["options"].as_array().expect("options list");
    assert_eq!(options.len(), 1);
    assert_eq!(options[0]["cleaner"], "winapp2_fixture_browser");
    assert_eq!(json["ruleIssues"].as_array().map(Vec::len), Some(1));
}

#[test]
fn missing_winapp2_file_exits_with_2() {
    let output = flushr(&["scan", "--winapp2", "missing.ini"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing.ini"));
}

#[test]
fn unknown_cleaner_exits_with_2() {
    let output = flushr(&["scan", "--cleaner", "no_such_cleaner"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("no_such_cleaner"));
}
