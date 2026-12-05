//! Replacing the stored file with a newer download, keeping the last good one on failure.

use std::path::Path;

use flushr_core::rules::RuleSet;

use crate::fetch::{FetchError, fetch};
use crate::store::{self, Meta, StoreError};

/// What an update did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// A new file was stored.
    Updated {
        /// Its version.
        version: String,
        /// Community sources it defines.
        sources: usize,
        /// Version stored before, if any.
        previous: Option<String>,
    },
    /// The download has the stored version; nothing was written.
    UpToDate {
        /// The version.
        version: String,
    },
}

/// Why an update failed. The stored file is unchanged in every case.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// The download failed.
    #[error(transparent)]
    Fetch(#[from] FetchError),
    /// The download has no version header or defines no source.
    #[error("the download does not look like winapp2.ini ({0})")]
    NotWinapp2(&'static str),
    /// The stored file could not be read or written.
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Downloads `url` and stores it in `dir` when it is a valid winapp2.ini with another
/// version than the stored one. `now` is the time in seconds since the Unix epoch.
///
/// # Errors
///
/// See [`UpdateError`]; the stored file is left as it was.
pub fn update(dir: &Path, url: &str, shipped: &RuleSet, now: u64) -> Result<Outcome, UpdateError> {
    let text = fetch(url)?;
    store_text(dir, &text, url, shipped, now)
}

/// The checks and storage of [`update`], for text already downloaded.
pub(crate) fn store_text(
    dir: &Path,
    text: &str,
    url: &str,
    shipped: &RuleSet,
    now: u64,
) -> Result<Outcome, UpdateError> {
    let community = crate::load(text, shipped);
    let version = community
        .version
        .ok_or(UpdateError::NotWinapp2("no `; Version:` header"))?;
    if community.rules.cleaners.is_empty() {
        return Err(UpdateError::NotWinapp2("no cleaner entries"));
    }
    let previous = store::read(dir)
        .ok()
        .flatten()
        .and_then(|stored| stored.meta.version);
    if previous.as_deref() == Some(version.as_str()) {
        return Ok(Outcome::UpToDate { version });
    }
    let meta = Meta {
        version: Some(version.clone()),
        downloaded: now,
        url: url.to_owned(),
        bytes: text.len() as u64,
    };
    store::write(dir, text, &meta)?;
    Ok(Outcome::Updated {
        version,
        sources: community.rules.cleaners.len(),
        previous,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const V1: &str = "; Version: 1\n[Foo Cache *]\nLangSecRef=3024\nFileKey1=%Temp%\\Foo|*.*\n";
    const V2: &str = "; Version: 2\n[Foo Cache *]\nLangSecRef=3024\nFileKey1=%Temp%\\Foo|*.*\n";
    const URL: &str = "https://example.test/Winapp2.ini";

    #[test]
    fn updates_then_reports_up_to_date() {
        let dir = tempfile::tempdir().unwrap();
        let shipped = RuleSet::default();
        assert_eq!(
            store_text(dir.path(), V1, URL, &shipped, 10).unwrap(),
            Outcome::Updated {
                version: "1".into(),
                sources: 1,
                previous: None
            }
        );
        assert_eq!(
            store_text(dir.path(), V1, URL, &shipped, 20).unwrap(),
            Outcome::UpToDate {
                version: "1".into()
            }
        );
        assert_eq!(
            store::read(dir.path()).unwrap().unwrap().meta.downloaded,
            10
        );
        assert_eq!(
            store_text(dir.path(), V2, URL, &shipped, 30).unwrap(),
            Outcome::Updated {
                version: "2".into(),
                sources: 1,
                previous: Some("1".into())
            }
        );
    }

    #[test]
    fn invalid_downloads_keep_the_last_good_file() {
        let dir = tempfile::tempdir().unwrap();
        let shipped = RuleSet::default();
        store_text(dir.path(), V1, URL, &shipped, 10).unwrap();
        for bad in ["<html><body>Not found</body></html>", "; Version: 3\n"] {
            let error = store_text(dir.path(), bad, URL, &shipped, 20).unwrap_err();
            assert!(
                error.to_string().contains("does not look like winapp2.ini"),
                "{error}"
            );
        }
        let stored = store::read(dir.path()).unwrap().unwrap();
        assert_eq!(stored.text, V1);
        assert_eq!(stored.meta.version.as_deref(), Some("1"));
    }
}
