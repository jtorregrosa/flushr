//! `flushr cookies` against a temporary configuration folder.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

fn flushr(config: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flushr"))
        .env("FLUSHR_CONFIG_DIR", config)
        .args(args)
        .output()
        .expect("flushr runs")
}

#[test]
fn keep_adds_and_removes_domains() {
    let config = TempDir::new().unwrap();

    let added = flushr(
        config.path(),
        &["cookies", "keep", "--add", ".GitHub.com", "--json"],
    );
    assert_eq!(added.status.code(), Some(0));
    assert_eq!(
        serde_json::from_slice::<Vec<String>>(&added.stdout).unwrap(),
        ["github.com"]
    );
    assert!(config.path().join("cookies-to-keep.json").exists());

    let removed = flushr(
        config.path(),
        &["cookies", "keep", "--remove", "github.com"],
    );
    assert_eq!(removed.status.code(), Some(0));
    assert_eq!(removed.stdout, b"");
}

#[test]
fn invalid_domains_change_nothing() {
    let config = TempDir::new().unwrap();
    flushr(config.path(), &["cookies", "keep", "--add", "github.com"]);
    let before = fs::read(config.path().join("cookies-to-keep.json")).unwrap();

    let output = flushr(
        config.path(),
        &["cookies", "keep", "--add", "example.com", "--add", "a b"],
    );

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        fs::read(config.path().join("cookies-to-keep.json")).unwrap(),
        before
    );
}

#[test]
fn unreadable_keep_list_exits_2() {
    let config = TempDir::new().unwrap();
    fs::write(config.path().join("cookies-to-keep.json"), "{ not a list").unwrap();

    for args in [&["cookies", "keep"][..], &["cookies", "hosts"][..]] {
        let output = flushr(config.path(), args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_ne!(output.stderr, Vec::<u8>::new());
    }
}

#[test]
fn hosts_are_listed_as_json() {
    let config = TempDir::new().unwrap();
    let output = flushr(config.path(), &["cookies", "hosts", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(value["hosts"].is_array());
    assert!(value["errors"].is_array());
}
