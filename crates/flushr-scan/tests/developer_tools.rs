//! The shipped developer tool cleaners against temporary trees: caches go, tools and
//! environments stay.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

use flushr_core::rules::RuleSet;
use flushr_scan::{
    CancelToken, Environment, MemoryRegistry, ScanReport, ScanRequest, Scanner, Target,
};
use tempfile::TempDir;

fn shipped(ids: &[&str]) -> RuleSet {
    let (rules, report) = flushr_cleanerml::load_embedded();
    assert!(report.is_empty());
    RuleSet {
        cleaners: rules
            .cleaners
            .into_iter()
            .filter(|c| ids.contains(&c.id.as_str()))
            .collect(),
    }
}

fn write(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"x").unwrap();
}

fn scan(rules: &RuleSet, root: &Path) -> ScanReport {
    let profile = root.join("profile");
    let local = root.join("local");
    let env = Environment::from_pairs([
        ("USERPROFILE", profile.to_string_lossy().as_ref()),
        ("LOCALAPPDATA", local.to_string_lossy().as_ref()),
    ]);
    Scanner::new(rules, env, Box::new(MemoryRegistry::default())).scan(
        &ScanRequest::default(),
        None,
        &CancelToken::new(),
    )
}

fn found(report: &ScanReport) -> Vec<PathBuf> {
    report
        .options
        .iter()
        .flat_map(|o| o.items.iter())
        .filter_map(|item| match &item.target {
            Target::Path { path } => Some(path.clone()),
            Target::Registry { .. } | Target::Native { .. } => None,
        })
        .collect()
}

#[test]
fn cargo_keeps_installed_tools() {
    let dir = TempDir::new().unwrap();
    let cargo = dir.path().join(r"profile\.cargo");
    write(&cargo.join(r"registry\cache\index\x.crate"));
    write(&cargo.join(r"bin\tool.exe"));
    write(&cargo.join(".crates2.json"));
    let items = found(&scan(&shipped(&["cargo"]), dir.path()));
    assert!(items.contains(&cargo.join(r"registry\cache\index\x.crate")));
    assert!(items.iter().all(|p| p.starts_with(cargo.join("registry"))));
}

#[test]
fn poetry_keeps_environments() {
    let dir = TempDir::new().unwrap();
    let cache = dir.path().join(r"local\pypoetry\Cache");
    write(&cache.join(r"cache\a"));
    write(&cache.join(r"artifacts\b"));
    write(&cache.join(r"virtualenvs\env\c"));
    let items = found(&scan(&shipped(&["poetry"]), dir.path()));
    assert!(items.contains(&cache.join(r"cache\a")));
    assert!(items.contains(&cache.join(r"artifacts\b")));
    assert!(
        !items
            .iter()
            .any(|p| p.starts_with(cache.join("virtualenvs")))
    );
}

#[test]
fn dart_keeps_activated_tools() {
    let dir = TempDir::new().unwrap();
    let pub_cache = dir.path().join(r"local\Pub\Cache");
    write(&pub_cache.join(r"hosted\pub.dev\http-1.0.0\lib\a.dart"));
    write(&pub_cache.join(r"bin\tool.bat"));
    write(&pub_cache.join(r"global_packages\tool\pubspec.lock"));
    let items = found(&scan(&shipped(&["dart"]), dir.path()));
    assert!(items.contains(&pub_cache.join(r"hosted\pub.dev\http-1.0.0\lib\a.dart")));
    assert!(items.iter().all(|p| !p.starts_with(pub_cache.join("bin"))
        && !p.starts_with(pub_cache.join("global_packages"))));
}

#[test]
fn android_emulator_keeps_saved_snapshots_and_disks() {
    let dir = TempDir::new().unwrap();
    let avd = dir.path().join(r"profile\.android\avd\Pixel.avd");
    write(&avd.join(r"snapshots\default_boot\ram.img"));
    write(&avd.join(r"snapshots\before_login\ram.img"));
    write(&avd.join("userdata-qemu.img.qcow2"));
    let items = found(&scan(&shipped(&["android_emulator"]), dir.path()));
    let quick_boot = avd.join(r"snapshots\default_boot");
    assert!(items.contains(&quick_boot.join("ram.img")));
    assert!(items.contains(&quick_boot));
    assert!(items.iter().all(|p| p.starts_with(&quick_boot)));
}

#[test]
fn pnpm_and_bun_stores_are_found_whole() {
    let dir = TempDir::new().unwrap();
    let store = dir.path().join("local").join("pnpm").join("store");
    let bun = dir
        .path()
        .join("profile")
        .join(".bun")
        .join("install")
        .join("cache");
    write(&store.join("v10").join("files").join("ab").join("cdef"));
    write(&bun.join("left-pad@1.3.0").join("index.js"));
    let items = found(&scan(&shipped(&["pnpm", "bun"]), dir.path()));
    assert!(items.contains(&store.join("v10").join("files").join("ab").join("cdef")));
    assert!(items.contains(&bun.join("left-pad@1.3.0").join("index.js")));
}

#[test]
fn conda_keeps_environments() {
    let dir = TempDir::new().unwrap();
    let install = dir.path().join("profile").join("miniforge3");
    let pkgs = install.join("pkgs");
    write(&pkgs.join("python-3.13.18-h749f706_101_cp313.conda"));
    write(
        &pkgs
            .join("python-3.13.18-h749f706_101_cp313")
            .join("python.exe"),
    );
    write(&install.join("envs").join("work").join("python.exe"));
    write(&install.join("python.exe"));
    let user_cache = dir
        .path()
        .join("local")
        .join("conda")
        .join("conda")
        .join("pkgs");
    write(&user_cache.join("six-1.17.0.conda"));
    let items = found(&scan(&shipped(&["conda"]), dir.path()));
    assert!(items.contains(&pkgs.join("python-3.13.18-h749f706_101_cp313.conda")));
    assert!(
        items.contains(
            &pkgs
                .join("python-3.13.18-h749f706_101_cp313")
                .join("python.exe")
        )
    );
    assert!(items.contains(&user_cache.join("six-1.17.0.conda")));
    assert!(
        items
            .iter()
            .all(|p| p.starts_with(&pkgs) || p.starts_with(&user_cache))
    );
}
