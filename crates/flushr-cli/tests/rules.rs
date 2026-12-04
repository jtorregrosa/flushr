//! `flushr rules` end to end.

use std::process::Command;

#[test]
fn lists_google_chrome_and_succeeds() {
    let output = Command::new(env!("CARGO_BIN_EXE_flushr"))
        .arg("rules")
        .output()
        .expect("run flushr");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("utf-8");
    assert!(stdout.lines().any(|l| l == "google_chrome  Google Chrome"));
    assert!(stdout.lines().any(|l| l.starts_with("  cache  Cache")));
}
