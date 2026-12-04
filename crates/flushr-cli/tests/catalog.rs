//! Checks the shipped catalog data against the shipped rules through `flushr catalog`.
#![allow(clippy::expect_used)]

use std::process::Command;

fn catalog_json() -> (serde_json::Value, bool) {
    let output = Command::new(env!("CARGO_BIN_EXE_flushr"))
        .args(["catalog", "--json"])
        .output()
        .expect("flushr runs");
    let json = serde_json::from_slice(&output.stdout).expect("valid JSON");
    (json, output.status.success())
}

fn option<'a>(json: &'a serde_json::Value, source: &str, option: &str) -> &'a serde_json::Value {
    let source = json["sources"]
        .as_array()
        .expect("sources")
        .iter()
        .find(|s| s["id"] == source)
        .expect("source exists");
    source["options"]
        .as_array()
        .expect("options")
        .iter()
        .find(|o| o["id"] == option)
        .expect("option exists")
}

#[test]
fn shipped_catalog_data_is_complete() {
    let (json, success) = catalog_json();
    assert_eq!(json["issues"], serde_json::json!([]));
    assert!(success);
}

#[test]
fn system_comes_first() {
    let (json, _) = catalog_json();
    assert_eq!(json["sources"][0]["id"], "system");
}

#[test]
fn chrome_is_a_browser_with_risky_options_off() {
    let (json, _) = catalog_json();
    let chrome = json["sources"]
        .as_array()
        .expect("sources")
        .iter()
        .find(|s| s["id"] == "google_chrome")
        .expect("google_chrome");
    assert_eq!(chrome["category"], "browsers");

    let passwords = option(&json, "google_chrome", "passwords");
    assert_eq!(passwords["risk"]["tag"], "IRREVERSIBLE");
    assert_eq!(passwords["risk"]["level"], "danger");
    assert_eq!(passwords["defaultOn"], false);

    let cookies = option(&json, "google_chrome", "cookies");
    assert_eq!(cookies["risk"]["tag"], "SIGNS OUT");
    assert_eq!(cookies["defaultOn"], false);

    assert_eq!(
        option(&json, "google_chrome", "crash_reports")["defaultOn"],
        true
    );
    assert_eq!(option(&json, "google_chrome", "cache")["supported"], false);
}

#[test]
fn deepscan_is_expert_only() {
    let (json, _) = catalog_json();
    let node_modules = option(&json, "deepscan", "node_modules");
    assert_eq!(node_modules["expert"], true);
    assert_eq!(node_modules["defaultOn"], false);
}
