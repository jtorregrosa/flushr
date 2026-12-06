//! Settings that shape the rule set: custom locations, and the retired deep scan.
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
fn the_retired_deep_scan_is_an_unknown_cleaner() {
    let dir = tempfile::tempdir().expect("tempdir");
    let refused = flushr(dir.path(), &["flush", "--dry-run", "--cleaner", "deepscan"]);
    assert_eq!(refused.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(stderr.contains("unknown cleaner `deepscan`"), "{stderr}");
    assert_eq!(refused.stdout, Vec::<u8>::new());
}

#[test]
fn custom_locations_become_the_custom_source() {
    let dir = tempfile::tempdir().expect("tempdir");
    let junk = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(junk.path().join("old")).expect("folder");
    std::fs::write(junk.path().join("a.log"), b"0123456789").expect("file");
    std::fs::write(junk.path().join("old").join("b.log"), b"01234").expect("file");
    let location = junk.path().to_str().expect("UTF-8 path");

    let set = flushr(
        dir.path(),
        &["settings", "set", "cleaning.custom_locations", location],
    );
    assert_eq!(set.status.code(), Some(0));

    let catalog = json(&flushr(dir.path(), &["catalog", "--json"]));
    let custom = catalog["sources"]
        .as_array()
        .expect("sources")
        .iter()
        .find(|source| source["id"] == "custom")
        .expect("custom source");
    assert_eq!(custom["category"], "system");
    assert_eq!(custom["options"][0]["id"], "locations");
    assert_eq!(custom["options"][0]["defaultOn"], false);

    let scan = flushr(dir.path(), &["scan", "--cleaner", "custom", "--json"]);
    assert_eq!(scan.status.code(), Some(0));
    let scan = json(&scan);
    assert_eq!(scan["options"][0]["option"], "locations");
    assert_eq!(scan["options"][0]["files"], 2);
    assert_eq!(scan["options"][0]["bytes"], 15);
}
