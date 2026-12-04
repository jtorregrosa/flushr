//! Line parser for winapp2.ini.
//!
//! The parser is deliberately small: it splits the text into entries and `key=value` lines,
//! keeps line numbers and reports anything it does not understand. It knows nothing about
//! what the keys mean; that is [`crate::translate`]'s job.

use std::collections::HashSet;

use crate::{Issue, IssueReason};

/// One `key=value` line of an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyLine {
    /// Key name, lower-cased, without its numeric suffix (`filekey` for `FileKey12`).
    pub(crate) stem: String,
    /// The key as written, for messages.
    pub(crate) key: String,
    /// Value with surrounding white space trimmed.
    pub(crate) value: String,
    /// 1-based line number.
    pub(crate) line: usize,
}

/// One `[Name *]` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Name between the brackets, as written.
    pub(crate) name: String,
    /// 1-based line number of the header.
    pub(crate) line: usize,
    /// Keys in file order.
    pub(crate) keys: Vec<KeyLine>,
}

/// The parsed file.
#[derive(Debug, Default)]
pub(crate) struct Parsed {
    /// Value of the `; Version:` header comment.
    pub(crate) version: Option<String>,
    /// Entries in file order, without faulty and duplicate ones.
    pub(crate) entries: Vec<Entry>,
    /// Problems found while parsing.
    pub(crate) issues: Vec<Issue>,
}

/// Splits `text` into entries. A leading byte-order mark is ignored.
pub(crate) fn parse(text: &str) -> Parsed {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut parsed = Parsed::default();
    let mut current: Option<(Entry, bool)> = None;
    let mut seen: HashSet<String> = HashSet::new();

    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(comment) = trimmed.strip_prefix(';') {
            if parsed.version.is_none()
                && current.is_none()
                && let Some(version) = comment.trim().strip_prefix("Version:")
            {
                parsed.version = Some(version.trim().to_owned());
            }
            continue;
        }
        if let Some(header) = trimmed.strip_prefix('[') {
            finish(&mut parsed, current.take());
            let Some(name) = header.strip_suffix(']') else {
                parsed
                    .issues
                    .push(Issue::new(line, None, IssueReason::MalformedLine));
                continue;
            };
            let name = name.trim().to_owned();
            let duplicate = !seen.insert(name.clone());
            if duplicate {
                parsed.issues.push(Issue::new(
                    line,
                    Some(name.clone()),
                    IssueReason::DuplicateEntry,
                ));
            }
            let entry = Entry {
                name,
                line,
                keys: Vec::new(),
            };
            // A duplicate is still read so that its keys do not land in the previous entry.
            current = Some((entry, duplicate));
            continue;
        }
        let Some((entry, faulty)) = current.as_mut() else {
            parsed
                .issues
                .push(Issue::new(line, None, IssueReason::MalformedLine));
            continue;
        };
        let Some((key, value)) = trimmed.split_once('=') else {
            if !*faulty {
                parsed.issues.push(Issue::new(
                    line,
                    Some(entry.name.clone()),
                    IssueReason::MalformedLine,
                ));
            }
            *faulty = true;
            continue;
        };
        let key = key.trim();
        entry.keys.push(KeyLine {
            stem: key
                .trim_end_matches(|c: char| c.is_ascii_digit())
                .to_ascii_lowercase(),
            key: key.to_owned(),
            value: value.trim().to_owned(),
            line,
        });
    }
    finish(&mut parsed, current);
    parsed
}

fn finish(parsed: &mut Parsed, current: Option<(Entry, bool)>) {
    if let Some((entry, false)) = current {
        parsed.entries.push(entry);
    }
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::IssueReason;

    #[test]
    fn reads_version_entries_and_numbered_keys() {
        let text = "\u{feff}; Version: 261121\r\n; comment\r\n\r\n[App *]\r\nLangSecRef=3021\r\n\
                    FILEKEY12 = %Temp%\\App|*.tmp\r\n";
        let parsed = parse(text);
        assert_eq!(parsed.version.as_deref(), Some("261121"));
        assert_eq!(parsed.issues, []);
        let entry = &parsed.entries[0];
        assert_eq!(entry.name, "App *");
        assert_eq!(entry.line, 4);
        assert_eq!(entry.keys[1].stem, "filekey");
        assert_eq!(entry.keys[1].key, "FILEKEY12");
        assert_eq!(entry.keys[1].value, r"%Temp%\App|*.tmp");
        assert_eq!(entry.keys[1].line, 6);
    }

    #[test]
    fn duplicates_keep_the_first_entry() {
        let parsed = parse("[A *]\nSection=X\n[A *]\nSection=Y\n[B *]\nSection=Z\n");
        let names: Vec<&str> = parsed.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["A *", "B *"]);
        assert_eq!(parsed.entries[0].keys[0].value, "X");
        assert_eq!(parsed.issues.len(), 1);
        assert_eq!(parsed.issues[0].line, 3);
        assert_eq!(parsed.issues[0].reason, IssueReason::DuplicateEntry);
    }

    #[test]
    fn malformed_lines_drop_their_entry() {
        let parsed = parse("stray\n[A *]\nno equals sign\nSection=X\n[B *]\nSection=Y\n");
        let names: Vec<&str> = parsed.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["B *"]);
        let lines: Vec<usize> = parsed.issues.iter().map(|i| i.line).collect();
        assert_eq!(lines, [1, 3]);
    }
}
