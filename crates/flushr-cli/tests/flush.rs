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

#[test]
fn only_idle_projects_are_flushed() {
    let config = tempfile::tempdir().expect("tempdir");
    let root = tempfile::tempdir().expect("tempdir");
    let old = std::time::SystemTime::now() - std::time::Duration::from_hours(90 * 24);
    for (name, changed) in [("old", Some(old)), ("busy", None)] {
        let project = root.path().join(name);
        std::fs::create_dir_all(project.join("node_modules")).expect("create");
        std::fs::write(project.join("node_modules").join("a.js"), "x").expect("write");
        let manifest = project.join("package.json");
        std::fs::write(&manifest, "{}").expect("write");
        if let Some(time) = changed {
            std::fs::File::options()
                .write(true)
                .open(&manifest)
                .and_then(|file| file.set_modified(time))
                .expect("age the project");
        }
    }
    let output = Command::new(env!("CARGO_BIN_EXE_flushr"))
        .env("FLUSHR_CONFIG_DIR", config.path())
        .args([
            "flush",
            "--dry-run",
            "--json",
            "--option",
            "projects/node_modules",
        ])
        .arg("--project-root")
        .arg(root.path())
        .output()
        .expect("run flushr");
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    let option = &json["options"][0];
    assert_eq!(option["option"], "node_modules");
    // One file and its folder in the idle project; the busy project is not planned.
    assert_eq!(option["deleted"], 2, "{json}");
    assert_eq!(option["freed"], 1, "{json}");
    assert!(root.path().join("old").join("node_modules").exists());
}
