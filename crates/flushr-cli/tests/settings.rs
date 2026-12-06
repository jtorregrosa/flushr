//! `flushr settings` against a throwaway config folder.
#![allow(clippy::expect_used)]

use std::path::Path;
use std::process::{Command, Output};

fn flushr(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flushr"))
        .env("FLUSHR_CONFIG_DIR", dir)
        .args(args)
        .output()
        .expect("flushr runs")
}

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_slice(&output.stdout).expect("valid JSON")
}

#[test]
fn set_saves_and_shows_the_new_value() {
    let dir = tempfile::tempdir().expect("tempdir");
    let set = flushr(dir.path(), &["settings", "set", "general.units", "si"]);
    assert_eq!(set.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&set.stdout),
        "general.units = \"si\"\n"
    );

    let shown = flushr(dir.path(), &["settings", "--json"]);
    assert_eq!(shown.status.code(), Some(0));
    assert_eq!(json(&shown)["general.units"], "si");
    assert_eq!(json(&shown)["cleaning.only_installed"], true);
}

#[test]
fn unknown_keys_and_bad_values_save_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let unknown = flushr(dir.path(), &["settings", "set", "general.colour", "red"]);
    assert_eq!(unknown.status.code(), Some(2));
    let bad = flushr(dir.path(), &["settings", "set", "general.units", "bits"]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("general.units"));
    assert!(!dir.path().join("settings.toml").exists());
}

#[test]
fn damaged_settings_are_reported_and_reset_restores_defaults() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("settings.toml"), "not = [toml").expect("write");
    let shown = flushr(dir.path(), &["settings"]);
    assert_eq!(shown.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&shown.stderr).contains("kept a backup"));
    assert!(String::from_utf8_lossy(&shown.stdout).contains("general.theme = \"system\""));

    flushr(
        dir.path(),
        &["settings", "set", "cleaning.close_after_flush", "true"],
    );
    let reset = flushr(dir.path(), &["settings", "reset", "--json"]);
    assert_eq!(reset.status.code(), Some(0));
    assert_eq!(json(&reset)["cleaning.close_after_flush"], false);
}
