//! In-place edits of application data: keys of JSON files, sections of INI
//! files, the history of LibreOffice settings and the history rows of
//! browser databases.
//!
//! Every edit leaves a file it does not recognise untouched, rewrites a
//! file only when something was removed, and replaces it atomically.

mod ini;
mod json;
mod replace;
mod rows;
mod xcu;

use std::fs;
use std::io;
use std::path::Path;

use flushr_scan::Edit;

pub(crate) use rows::{RowCleaner, clean_rows};

/// Why an edit did not happen.
#[derive(Debug)]
pub(crate) enum EditError {
    /// The file is not in the format the command expects.
    Unrecognized,
    /// Another program holds the database locked.
    Busy,
    /// Reading or writing the file failed.
    Io(io::Error),
    /// SQLite reported an error other than a lock.
    Sqlite(String),
}

impl From<io::Error> for EditError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

const BOM: char = '\u{feff}';

/// Applies `edit` to the text file at `path` and returns the bytes freed.
/// A dry run only checks that the file is in the expected format.
pub(crate) fn edit_file(path: &Path, edit: &Edit, dry_run: bool) -> Result<u64, EditError> {
    let bytes = fs::read(path)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| EditError::Unrecognized)?;
    let (bom, body) = match text.strip_prefix(BOM) {
        Some(body) => (true, body),
        None => (false, text),
    };
    let edited = match edit {
        Edit::Json { address } => json::remove(body, address)?,
        Edit::Ini { section, parameter } => ini::remove(body, section, parameter.as_deref()),
        Edit::OfficeRegistryModifications => xcu::remove_history(body)?,
    };
    let Some(edited) = edited else {
        return Ok(0);
    };
    if dry_run {
        return Ok(0);
    }
    let mut new = String::with_capacity(edited.len() + BOM.len_utf8());
    if bom {
        new.push(BOM);
    }
    new.push_str(&edited);
    replace::replace(path, new.as_bytes())?;
    Ok(u64::try_from(bytes.len().saturating_sub(new.len())).unwrap_or(0))
}
