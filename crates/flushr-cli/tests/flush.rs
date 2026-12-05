//! `flushr flush` end to end. These tests only use `--dry-run` or invalid arguments, so they
//! never delete anything on the machine that runs them.

#![allow(clippy::expect_used)]

use std::process::Command;

fn flushr(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_flushr"))
        .args(args)
        .output()
        .expect("run flushr")
}

#[test]
fn refuses_to_run_without_dry_run_or_yes() {
    let output = flushr(&["flush", "--cleaner", "windows_explorer"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout.len(), 0);
}

#[test]
fn dry_run_reports_without_deleting() {
    let output = flushr(&[
        "flush",
        "--dry-run",
        "--cleaner",
        "windows_explorer",
        "--json",
    ]);
    assert_ne!(
        output.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(json["dryRun"], true);
    let options = json["options"].as_array().expect("options list");
    assert!(options.iter().all(|o| o["cleaner"] == "windows_explorer"));
}

#[test]
fn unknown_or_unsupported_options_exit_with_2() {
    for option in [
        "windows_explorer/nope",
        "windows_explorer/thumbnails",
        "nope",
    ] {
        let output = flushr(&["flush", "--dry-run", "--option", option]);
        assert_eq!(output.status.code(), Some(2), "{option}");
    }
}

#[test]
fn dry_run_and_yes_conflict() {
    let output = flushr(&["flush", "--dry-run", "--yes"]);
    assert_eq!(output.status.code(), Some(2));
}
