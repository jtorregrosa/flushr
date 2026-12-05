//! The NTFS index against the folder walk, on a real temp tree. Reading file records needs an
//! elevated process, so the test is ignored; run it from an elevated shell:
//! `cargo test -p flushr-clean --test ntfs -- --ignored`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests"
)]

use std::fs;
use std::process::Command;

use flushr_clean::os::elevation::is_elevated;
use flushr_clean::os::ntfs::SystemVolumes;
use flushr_core::rules::RuleSet;
use flushr_scan::{
    CancelToken, Environment, MemoryRegistry, ScanEvent, ScanRequest, Scanner, Target,
};

fn rules(root: &str) -> RuleSet {
    let xml = format!(
        r#"<cleaner id="demo"><label>Demo</label>
             <option id="all"><label>All</label><description>Everything</description>
               <action command="delete" search="walk.all" path="{root}"/>
             </option></cleaner>"#
    );
    let (rules, report) = flushr_cleanerml::load([("demo.xml", xml.as_str())]);
    assert_eq!(report.issues, Vec::new());
    rules
}

fn items(scanner: &Scanner<'_>) -> (Vec<(String, String, u64)>, Vec<ScanEvent>) {
    let (sender, receiver) = crossbeam_channel::unbounded();
    let report = scanner.scan(&ScanRequest::default(), Some(&sender), &CancelToken::new());
    drop(sender);
    let mut items: Vec<(String, String, u64)> = report
        .options
        .iter()
        .flat_map(|option| &option.items)
        .map(|item| {
            let Target::Path { path } = &item.target else {
                panic!("paths only");
            };
            (
                path.display().to_string().to_lowercase(),
                format!("{:?}", item.kind),
                item.bytes,
            )
        })
        .collect();
    items.sort();
    (items, receiver.into_iter().collect())
}

#[test]
#[ignore = "needs an elevated process"]
fn index_lists_what_the_walk_lists() {
    assert!(is_elevated().unwrap(), "run from an elevated shell");
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("T");
    fs::create_dir_all(root.join("sub").join("deeper")).unwrap();
    fs::write(root.join("a.txt"), b"0123456789").unwrap();
    fs::write(root.join("sub").join("b.txt"), vec![7u8; 5000]).unwrap();
    fs::write(
        root.join("sub").join("deeper").join("Ünïcode name.log"),
        b"x",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("target")).unwrap();
    fs::write(
        dir.path().join("target").join("hidden.txt"),
        b"never listed",
    )
    .unwrap();
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(root.join("j"))
        .arg(dir.path().join("target"))
        .status()
        .unwrap();
    assert!(status.success());

    let rules = rules(&root.display().to_string());
    let walked = Scanner::new(
        &rules,
        Environment::from_pairs::<_, &str, &str>([]),
        Box::new(MemoryRegistry::default()),
    );
    let indexed = Scanner::new(
        &rules,
        Environment::from_pairs::<_, &str, &str>([]),
        Box::new(MemoryRegistry::default()),
    )
    .with_volumes(Box::new(SystemVolumes));

    let (expected, _) = items(&walked);
    let (got, events) = items(&indexed);
    assert!(
        events.iter().any(|event| matches!(
            event,
            ScanEvent::VolumeIndexed {
                entries: Some(_),
                ..
            }
        )),
        "the volume was indexed: {events:?}"
    );
    assert_eq!(got, expected);
    assert!(
        got.iter()
            .any(|(path, kind, _)| path.ends_with("\\j") && kind == "Link")
    );
    assert!(!got.iter().any(|(path, ..)| path.contains("hidden.txt")));
}
