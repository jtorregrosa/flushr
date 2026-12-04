//! `--winapp2 <FILE>`: load community rules from a winapp2.ini file on disk.

use std::fs;
use std::path::Path;

use flushr_core::rules::RuleSet;
use flushr_winapp2::Community;

/// Reads and loads the file against the shipped rules.
///
/// Returns the message to print (and exit 2 with) when the file cannot be read or is not
/// UTF-8. Problems inside the file are returned in [`Community::issues`].
pub(crate) fn read(path: &Path, shipped: &RuleSet) -> Result<Community, String> {
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|e| format!("cannot read {}: not UTF-8 text ({e})", path.display()))?;
    Ok(flushr_winapp2::load(text, shipped))
}

/// The file's issues, formatted as `winapp2.ini:<line> [<entry>]: <reason>`.
pub(crate) fn issue_messages(community: &Community) -> Vec<String> {
    community
        .issues
        .iter()
        .map(|issue| format!("winapp2.ini:{issue}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{issue_messages, read};
    use flushr_core::rules::RuleSet;

    #[test]
    fn missing_and_binary_files_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.ini");
        assert!(
            read(&missing, &RuleSet::default())
                .unwrap_err()
                .contains("missing.ini")
        );

        let binary = dir.path().join("binary.ini");
        std::fs::write(&binary, [0xff, 0xfe, 0x00]).unwrap();
        assert!(
            read(&binary, &RuleSet::default())
                .unwrap_err()
                .contains("not UTF-8")
        );
    }

    #[test]
    fn issues_name_the_file_line_and_entry() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("w.ini");
        std::fs::write(
            &file,
            "[Broken *]\nLangSecRef=3021\nFileKey1=relative\\path|*.*\n",
        )
        .unwrap();
        let community = read(&file, &RuleSet::default()).unwrap();
        let messages = issue_messages(&community);
        assert_eq!(messages.len(), 1);
        assert!(
            messages[0].starts_with("winapp2.ini:3 [Broken *]: "),
            "{messages:?}"
        );
    }
}
