//! CleanerML parser.
//!
//! flushr embeds BleachBit's CleanerML definitions (`cleaners/*.xml`, GPL-3.0) in the binary and
//! parses them at startup into [`flushr_core::rules`] types. Parsing is strict about structure
//! and lenient about unknown attributes, so upstream additions do not break startup. Only rules
//! for Windows are kept. Every rejected rule is dropped at the smallest enclosing unit (its
//! option, or its cleaner) and reported in a [`LoadReport`] with its file and line.
//!
//! Rule files with a document type declaration or a non-predefined entity reference are
//! rejected before any rule is read from them.
//!
//! ```
//! let (rules, report) = flushr_cleanerml::load_embedded();
//! assert!(report.is_empty());
//! let chrome = rules.cleaner("google_chrome").expect("shipped");
//! assert_eq!(chrome.label, "Google Chrome");
//! ```
#![forbid(unsafe_code)]

mod convert;
mod report;
mod xml;

use flushr_core::rules::RuleSet;

pub use report::{IssueReason, LoadReport, RuleIssue};

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded.rs"));
}

/// The rule files compiled into this build as `(file name, contents)`, sorted by name.
#[must_use]
pub fn embedded_files() -> &'static [(&'static str, &'static str)] {
    embedded::FILES
}

/// Loads the rules compiled into this build.
///
/// The report is empty for the shipped rules (a test guarantees it).
#[must_use]
pub fn load_embedded() -> (RuleSet, LoadReport) {
    load(embedded_files().iter().copied())
}

/// Loads rules from `(file name, contents)` pairs.
///
/// Files are processed in file-name order, so when two files define the same cleaner id the
/// one from the first file wins and the other is reported. Cleaners come back sorted by id.
///
/// ```
/// let xml = r#"<cleaner id="demo">
///   <label>Demo</label>
///   <option id="logs">
///     <label>Logs</label>
///     <description>Delete logs</description>
///     <action command="delete" search="glob" path="%Temp%\demo\*.log"/>
///     <action command="format_disk" search="file" path="C:\"/>
///   </option>
/// </cleaner>"#;
/// let (rules, report) = flushr_cleanerml::load([("demo.xml", xml)]);
/// assert!(rules.cleaners.is_empty());
/// assert_eq!(report.issues.len(), 1);
/// assert_eq!(report.issues[0].to_string(), "demo.xml:7 [demo/logs]: unknown command `format_disk`");
/// ```
pub fn load<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> (RuleSet, LoadReport) {
    let mut files: Vec<(&str, &str)> = files.into_iter().collect();
    files.sort_by(|a, b| a.0.cmp(b.0));

    let mut report = LoadReport::default();
    let mut loaded: Vec<(flushr_core::rules::Cleaner, &str)> = Vec::new();

    for (file, src) in files {
        let root = match xml::parse(src) {
            Ok(root) => root,
            Err(failure) => {
                report.issues.push(RuleIssue {
                    file: file.to_owned(),
                    line: failure.line,
                    cleaner: None,
                    option: None,
                    reason: failure.reason,
                });
                continue;
            }
        };
        let line = root.line;
        let Some(cleaner) = convert::Converter::new(file, &mut report.issues).cleaner(&root) else {
            continue;
        };
        if let Some((_, first_file)) = loaded.iter().find(|(c, _)| c.id == cleaner.id) {
            report.issues.push(RuleIssue {
                file: file.to_owned(),
                line,
                cleaner: Some(cleaner.id.clone()),
                option: None,
                reason: IssueReason::DuplicateCleaner {
                    first_file: (*first_file).to_owned(),
                },
            });
            continue;
        }
        loaded.push((cleaner, file));
    }

    let mut cleaners: Vec<_> = loaded.into_iter().map(|(c, _)| c).collect();
    cleaners.sort_by(|a, b| a.id.cmp(&b.id));
    (RuleSet { cleaners }, report)
}

#[cfg(test)]
mod tests {
    use super::embedded_files;

    #[test]
    fn embeds_the_pinned_corpus_and_authored_rules_sorted() {
        let files = embedded_files();
        // 107 of the 108 vendored BleachBit files (not the retired `deepscan.xml`) plus
        // `system.xml`, 20 developer tool cleaners, `projects.xml`, `leftovers.xml`,
        // `docker_engine.xml` and `virtual_disks.xml`.
        assert_eq!(files.len(), 135);
        assert!(files.iter().any(|(name, _)| *name == "system.xml"));
        assert!(files.iter().any(|(name, _)| *name == "leftovers.xml"));
        assert!(files.iter().all(|(name, _)| *name != "deepscan.xml"));
        assert!(files.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(files.iter().all(|(name, src)| {
            std::path::Path::new(name)
                .extension()
                .is_some_and(|ext| ext == "xml")
                && !src.is_empty()
        }));
    }
}
