//! SQLite row cleaners: remove the history rows of browser databases and keep
//! everything else, including what bookmarks need.

use std::collections::BTreeSet;
use std::path::Path;

use rusqlite::{Connection, ErrorCode, OpenFlags, Transaction};

use super::EditError;
use crate::cookie::stored_size;
use crate::sqlite::{self, BUSY_TIMEOUT};

/// A browser database cleaner, named after its CleanerML command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowCleaner {
    /// `chrome.autofill`: form entries and saved addresses in `Web Data`.
    ChromeAutofill,
    /// `chrome.databases_db`: web SQL database records of web sites.
    ChromeDatabasesDb,
    /// `chrome.favicons`: icons of pages no longer in the history.
    ChromeFavicons,
    /// `chrome.history`: visited pages, downloads and searches.
    ChromeHistory,
    /// `chrome.keywords`: search engines added by sites, usage counts.
    ChromeKeywords,
    /// `mozilla.favicons`: icons of pages that are not bookmarked.
    MozillaFavicons,
    /// `mozilla.url.history`: visited pages that are not bookmarked.
    MozillaUrlHistory,
}

const AUTOFILL_TABLES: [&str; 8] = [
    "autofill",
    "autofill_profile_names",
    "autofill_profile_emails",
    "autofill_profile_phones",
    "autofill_profiles",
    "local_addresses",
    "local_addresses_type_tokens",
    "server_addresses",
];

const CHROME_HISTORY_TABLES: [&str; 6] = [
    "visits",
    "keyword_search_terms",
    "downloads",
    "downloads_url_chains",
    "segments",
    "segment_usage",
];

impl RowCleaner {
    /// The cleaner for a CleanerML command, if it is a row cleaner.
    pub(crate) fn from_command(command: &str) -> Option<Self> {
        Some(match command {
            "chrome.autofill" => Self::ChromeAutofill,
            "chrome.databases_db" => Self::ChromeDatabasesDb,
            "chrome.favicons" => Self::ChromeFavicons,
            "chrome.history" => Self::ChromeHistory,
            "chrome.keywords" => Self::ChromeKeywords,
            "mozilla.favicons" => Self::MozillaFavicons,
            "mozilla.url.history" => Self::MozillaUrlHistory,
            _ => return None,
        })
    }

    /// Tables of which at least one must exist for the file to be recognised.
    fn main_tables(self) -> &'static [&'static str] {
        match self {
            Self::ChromeAutofill => &AUTOFILL_TABLES,
            Self::ChromeDatabasesDb => &["Databases"],
            Self::ChromeFavicons => &["icon_mapping"],
            Self::ChromeHistory => &["urls"],
            Self::ChromeKeywords => &["keywords"],
            Self::MozillaFavicons => &["moz_icons"],
            Self::MozillaUrlHistory => &["moz_places"],
        }
    }
}

impl From<rusqlite::Error> for EditError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Self::Busy,
            Some(ErrorCode::NotADatabase) => Self::Unrecognized,
            _ => Self::Sqlite(error.to_string()),
        }
    }
}

fn open(path: &Path, read_only: bool) -> Result<Connection, EditError> {
    if !sqlite::is_sqlite(path)? {
        return Err(EditError::Unrecognized);
    }
    let access = if read_only {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    } else {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    };
    let connection = Connection::open_with_flags(path, access | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    Ok(connection)
}

/// Removes the history rows `cleaner` targets from the database at `path`,
/// compacts it and returns the bytes freed. A dry run only checks that the
/// database is the one the cleaner expects.
pub(crate) fn clean_rows(
    path: &Path,
    cleaner: RowCleaner,
    dry_run: bool,
) -> Result<u64, EditError> {
    let mut connection = open(path, dry_run)?;
    let mut recognised = false;
    for table in cleaner.main_tables() {
        recognised |= connection.table_exists(None, *table)?;
    }
    if !recognised {
        return Err(EditError::Unrecognized);
    }
    if dry_run {
        return Ok(0);
    }
    let before = stored_size(path)?;
    let keep = kept_urls(path, cleaner)?;
    let transaction = connection.transaction()?;
    if let Some(urls) = &keep {
        fill_keep_table(&transaction, urls)?;
    }
    match cleaner {
        RowCleaner::ChromeAutofill => {
            for table in AUTOFILL_TABLES {
                delete_all(&transaction, table)?;
            }
        }
        RowCleaner::ChromeDatabasesDb => {
            transaction.execute("DELETE FROM Databases WHERE origin NOT LIKE 'chrome-%'", [])?;
        }
        RowCleaner::ChromeFavicons => chrome_favicons(&transaction)?,
        RowCleaner::ChromeHistory => chrome_history(&transaction)?,
        RowCleaner::ChromeKeywords => {
            transaction.execute("DELETE FROM keywords WHERE NOT date_created = 0", [])?;
            transaction.execute("UPDATE keywords SET usage_count = 0", [])?;
        }
        RowCleaner::MozillaFavicons => mozilla_favicons(&transaction, keep.as_ref())?,
        RowCleaner::MozillaUrlHistory => mozilla_url_history(&transaction)?,
    }
    transaction.commit()?;
    connection.execute_batch("DROP TABLE IF EXISTS temp.flushr_keep; VACUUM;")?;
    connection
        .close()
        .map_err(|(_, error)| EditError::from(error))?;
    Ok(before.saturating_sub(stored_size(path)?))
}

/// URLs whose rows must survive, read from the files next to the database.
fn kept_urls(path: &Path, cleaner: RowCleaner) -> Result<Option<BTreeSet<String>>, EditError> {
    let sibling = |name: &str| path.with_file_name(name);
    match cleaner {
        RowCleaner::ChromeHistory => chrome_bookmarks(&sibling("Bookmarks")).map(Some),
        RowCleaner::ChromeFavicons => {
            let history = sibling("History");
            if !history.exists() {
                return Ok(Some(BTreeSet::new()));
            }
            let connection = open(&history, true)?;
            if !connection.table_exists(None, "urls")? {
                return Err(EditError::Unrecognized);
            }
            strings(&connection, "SELECT url FROM urls WHERE url IS NOT NULL").map(Some)
        }
        RowCleaner::MozillaFavicons => {
            let places = sibling("places.sqlite");
            if !places.exists() {
                return Ok(Some(BTreeSet::new()));
            }
            let connection = open(&places, true)?;
            if !connection.table_exists(None, "moz_places")? {
                return Err(EditError::Unrecognized);
            }
            if !connection.table_exists(None, "moz_bookmarks")? {
                return Ok(Some(BTreeSet::new()));
            }
            strings(
                &connection,
                "SELECT url FROM moz_places WHERE url IS NOT NULL \
                 AND id IN (SELECT fk FROM moz_bookmarks WHERE fk IS NOT NULL)",
            )
            .map(Some)
        }
        _ => Ok(None),
    }
}

fn strings(connection: &Connection, sql: &str) -> Result<BTreeSet<String>, EditError> {
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
    let mut values = BTreeSet::new();
    for row in rows {
        values.insert(row?);
    }
    Ok(values)
}

/// URLs of the Chromium `Bookmarks` file. A missing file keeps nothing; a
/// file that is not JSON leaves the history untouched.
fn chrome_bookmarks(path: &Path) -> Result<BTreeSet<String>, EditError> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(error) => return Err(error.into()),
    };
    let text = std::str::from_utf8(&bytes).map_err(|_| EditError::Unrecognized)?;
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| EditError::Unrecognized)?;
    let mut urls = BTreeSet::new();
    collect_urls(&value, &mut urls);
    Ok(urls)
}

fn collect_urls(value: &serde_json::Value, urls: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            if map.get("type").and_then(serde_json::Value::as_str) == Some("url")
                && let Some(url) = map.get("url").and_then(serde_json::Value::as_str)
            {
                urls.insert(url.to_owned());
            }
            for child in map.values() {
                collect_urls(child, urls);
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                collect_urls(child, urls);
            }
        }
        _ => {}
    }
}

fn fill_keep_table(
    transaction: &Transaction<'_>,
    urls: &BTreeSet<String>,
) -> Result<(), EditError> {
    transaction.execute_batch("CREATE TEMP TABLE flushr_keep (url TEXT PRIMARY KEY)")?;
    let mut insert =
        transaction.prepare("INSERT OR IGNORE INTO temp.flushr_keep (url) VALUES (?1)")?;
    for url in urls {
        insert.execute([url])?;
    }
    Ok(())
}

fn exists(transaction: &Transaction<'_>, table: &str) -> Result<bool, EditError> {
    Ok(transaction.table_exists(Some("main"), table)?)
}

/// Runs `sql` when `table` exists.
fn run_if(transaction: &Transaction<'_>, table: &str, sql: &str) -> Result<(), EditError> {
    if exists(transaction, table)? {
        transaction.execute(sql, [])?;
    }
    Ok(())
}

fn delete_all(transaction: &Transaction<'_>, table: &str) -> Result<(), EditError> {
    run_if(transaction, table, &format!("DELETE FROM \"{table}\""))
}

fn chrome_history(transaction: &Transaction<'_>) -> Result<(), EditError> {
    transaction.execute(
        "DELETE FROM urls WHERE url NOT IN (SELECT url FROM temp.flushr_keep)",
        [],
    )?;
    transaction.execute(
        "UPDATE urls SET visit_count = 0, typed_count = 0, last_visit_time = 0",
        [],
    )?;
    for table in CHROME_HISTORY_TABLES {
        delete_all(transaction, table)?;
    }
    Ok(())
}

fn chrome_favicons(transaction: &Transaction<'_>) -> Result<(), EditError> {
    transaction.execute(
        "DELETE FROM icon_mapping WHERE page_url NOT IN (SELECT url FROM temp.flushr_keep)",
        [],
    )?;
    run_if(
        transaction,
        "favicon_bitmaps",
        "DELETE FROM favicon_bitmaps WHERE icon_id NOT IN (SELECT DISTINCT icon_id FROM icon_mapping)",
    )?;
    run_if(
        transaction,
        "favicons",
        "DELETE FROM favicons WHERE id NOT IN (SELECT DISTINCT icon_id FROM icon_mapping)",
    )
}

fn mozilla_url_history(transaction: &Transaction<'_>) -> Result<(), EditError> {
    if exists(transaction, "moz_bookmarks")? {
        transaction.execute(
            "DELETE FROM moz_places WHERE id NOT IN \
             (SELECT fk FROM moz_bookmarks WHERE fk IS NOT NULL)",
            [],
        )?;
    } else {
        transaction.execute("DELETE FROM moz_places", [])?;
    }
    transaction.execute(
        "UPDATE moz_places SET visit_count = 0, frecency = -1, last_visit_date = NULL",
        [],
    )?;
    run_if(
        transaction,
        "moz_annos",
        "DELETE FROM moz_annos WHERE place_id NOT IN (SELECT id FROM moz_places)",
    )?;
    if exists(transaction, "moz_origins")? {
        transaction.execute(
            "DELETE FROM moz_origins WHERE id NOT IN (SELECT DISTINCT origin_id FROM moz_places \
             WHERE origin_id IS NOT NULL)",
            [],
        )?;
        transaction.execute("UPDATE moz_origins SET frecency = -1", [])?;
    }
    run_if(
        transaction,
        "moz_meta",
        "DELETE FROM moz_meta WHERE key LIKE 'origin_frecency_%'",
    )?;
    delete_all(transaction, "moz_historyvisits")?;
    run_if(
        transaction,
        "moz_inputhistory",
        "DELETE FROM moz_inputhistory WHERE place_id NOT IN (SELECT id FROM moz_places)",
    )?;
    delete_all(transaction, "moz_hosts")
}

fn mozilla_favicons(
    transaction: &Transaction<'_>,
    keep: Option<&BTreeSet<String>>,
) -> Result<(), EditError> {
    run_if(
        transaction,
        "moz_pages_w_icons",
        "DELETE FROM moz_pages_w_icons WHERE page_url NOT IN (SELECT url FROM temp.flushr_keep)",
    )?;
    if exists(transaction, "moz_icons_to_pages")? {
        let pages = if exists(transaction, "moz_pages_w_icons")? {
            "DELETE FROM moz_icons_to_pages WHERE page_id NOT IN (SELECT id FROM moz_pages_w_icons)"
        } else {
            "DELETE FROM moz_icons_to_pages"
        };
        transaction.execute(pages, [])?;
    }
    let domains: BTreeSet<String> = keep
        .into_iter()
        .flatten()
        .filter_map(|url| domain(url))
        .collect();
    let orphans = if exists(transaction, "moz_icons_to_pages")? {
        "SELECT id, icon_url FROM moz_icons WHERE id NOT IN (SELECT icon_id FROM moz_icons_to_pages)"
    } else {
        "SELECT id, icon_url FROM moz_icons"
    };
    let mut doomed = Vec::new();
    {
        let mut statement = transaction.prepare(orphans)?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?))
        })?;
        for row in rows {
            let (id, url) = row?;
            let kept = url
                .as_deref()
                .and_then(domain)
                .is_some_and(|host| domains.contains(&host));
            if !kept {
                doomed.push(id);
            }
        }
    }
    let mut delete = transaction.prepare("DELETE FROM moz_icons WHERE id = ?1")?;
    for id in doomed {
        delete.execute([id])?;
    }
    Ok(())
}

/// `scheme://host` of a URL, lower-cased, ignoring Firefox's
/// `fake-favicon-uri:` prefix.
fn domain(url: &str) -> Option<String> {
    let url = url.strip_prefix("fake-favicon-uri:").unwrap_or(url);
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() {
        return None;
    }
    Some(format!("{scheme}://{host}").to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::{RowCleaner, domain};

    #[test]
    fn commands_map_to_cleaners() {
        assert_eq!(
            RowCleaner::from_command("chrome.history"),
            Some(RowCleaner::ChromeHistory)
        );
        assert_eq!(
            RowCleaner::from_command("mozilla.url.history"),
            Some(RowCleaner::MozillaUrlHistory)
        );
        assert_eq!(RowCleaner::from_command("cookie"), None);
    }

    #[test]
    fn domains_ignore_paths_and_the_fake_prefix() {
        assert_eq!(
            domain("https://Example.com/a?b").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            domain("fake-favicon-uri:https://example.com/").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(domain("data:image/png;base64,xx"), None);
    }
}
