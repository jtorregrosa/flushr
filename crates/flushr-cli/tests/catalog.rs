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
    let cache = option(&json, "google_chrome", "cache");
    assert_eq!(cache["supported"], true);
    assert_eq!(cache["defaultOn"], true);
    assert_eq!(
        option(&json, "windows_explorer", "thumbnails")["supported"],
        false
    );

    // The project kinds are tagged but on by default (the idle rule guards them),
    // except Python virtual environments.
    let modules = option(&json, "projects", "node_modules");
    assert_eq!(modules["risk"]["tag"], "LOSES DOWNLOADS");
    assert_eq!(modules["defaultOn"], true);
    assert_eq!(option(&json, "projects", "rust_target")["defaultOn"], true);
    assert_eq!(option(&json, "projects", "python_venv")["defaultOn"], false);
}

#[test]
fn winapp2_sources_join_the_catalog() {
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/winapp2.ini");
    let output = Command::new(env!("CARGO_BIN_EXE_flushr"))
        .args(["catalog", "--json", "--winapp2", fixture])
        .output()
        .expect("flushr runs");
    // The fixture has one faulty entry, so the command reports it and fails.
    assert_eq!(output.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid JSON");

    let source = json["sources"]
        .as_array()
        .expect("sources")
        .iter()
        .find(|s| s["id"] == "winapp2_fixture_browser")
        .expect("community source");
    assert_eq!(source["community"], true);
    assert_eq!(source["category"], "browsers");
    assert_eq!(source["options"][0]["defaultOn"], false);

    assert_eq!(json["skipped"][0]["cleaner"], "google_chrome");
    let issues = json["issues"].as_array().expect("issues");
    assert_eq!(issues.len(), 1);
    assert!(
        issues[0]
            .as_str()
            .is_some_and(|i| i.starts_with("winapp2.ini:") && i.contains("[Broken *]")),
        "{issues:?}"
    );
}

#[test]
fn leftover_files_replace_the_deep_scan() {
    let (json, _) = catalog_json();
    let sources = json["sources"].as_array().expect("sources");
    assert!(sources.iter().all(|s| s["id"] != "deepscan"));
    let leftovers = sources
        .iter()
        .find(|s| s["id"] == "leftovers")
        .expect("leftovers");
    assert_eq!(leftovers["category"], "system");
    assert!(leftovers.get("expert").is_none());
    for id in ["thumbs_db", "ds_store", "office_tmp"] {
        let found = option(&json, "leftovers", id);
        assert_eq!(found["defaultOn"], true, "{id}");
        assert!(found["risk"].is_null(), "{id}");
    }
}

#[test]
fn developer_tool_caches_are_tagged_by_their_cost() {
    let (json, _) = catalog_json();
    let npm_cache = option(&json, "npm", "cache");
    assert_eq!(npm_cache["risk"]["tag"], "LOSES DOWNLOADS");
    assert_eq!(npm_cache["defaultOn"], false);
    let npm_logs = option(&json, "npm", "logs");
    assert!(npm_logs["risk"].is_null());
    assert_eq!(npm_logs["defaultOn"], true);
    let build_cache = option(&json, "gradle", "build_cache");
    assert_eq!(build_cache["risk"]["tag"], "SLOW");
    assert_eq!(build_cache["defaultOn"], false);
    let gradle = json["sources"]
        .as_array()
        .expect("sources")
        .iter()
        .find(|s| s["id"] == "gradle")
        .expect("gradle");
    assert_eq!(gradle["category"], "dev");
}

#[test]
fn docker_engine_options_are_tagged_by_their_cost() {
    let (json, _) = catalog_json();
    let on = |id: &str| option(&json, "docker_engine", id)["defaultOn"].clone();
    assert_eq!(on("build_cache"), true);
    assert_eq!(on("dangling_images"), true);
    assert_eq!(on("unused_images"), false);
    assert_eq!(on("anonymous_volumes"), false);
    let volumes = option(&json, "docker_engine", "anonymous_volumes");
    assert_eq!(volumes["risk"]["tag"], "IRREVERSIBLE");
    assert_eq!(volumes["risk"]["level"], "danger");
}

#[test]
fn virtual_disks_are_slow_and_off_by_default() {
    let (json, _) = catalog_json();
    for id in ["docker_disk", "wsl_disks"] {
        let found = option(&json, "virtual_disks", id);
        assert_eq!(found["defaultOn"], false, "{id}");
        assert_eq!(found["risk"]["tag"], "SLOW", "{id}");
    }
}
