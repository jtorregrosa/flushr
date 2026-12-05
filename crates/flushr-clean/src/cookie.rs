//! `cookie`: removes the cookies of hosts that are not on the keep list.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use flushr_core::cookies::{KeepList, normalize_domain};
use rusqlite::{Connection, ErrorCode, OpenFlags};
use serde::Serialize;

use crate::sqlite::{self, BUSY_TIMEOUT};

/// Tables that hold cookies and the column with the host, per browser family.
const TABLES: [(&str, &str); 2] = [("cookies", "host_key"), ("moz_cookies", "host")];

/// Files SQLite keeps next to a database.
const SIDE_FILES: [&str; 2] = ["-wal", "-shm"];

/// Why cookies of a database were not cleaned.
#[derive(Debug)]
pub(crate) enum CookieError {
    /// Not SQLite, or no known cookie table.
    NotCookieDatabase,
    /// Another program holds the database.
    Busy,
    /// Reading or writing the file failed.
    Io(io::Error),
    /// SQLite reported another error.
    Sqlite(String),
}

impl From<rusqlite::Error> for CookieError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Self::Busy,
            Some(ErrorCode::NotADatabase) => Self::NotCookieDatabase,
            _ => Self::Sqlite(error.to_string()),
        }
    }
}

/// The SQLite side files of `path` (`-wal`, `-shm`).
pub(crate) fn side_files(path: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    SIDE_FILES.iter().map(move |suffix| {
        let mut name = OsString::from(path.as_os_str());
        name.push(suffix);
        PathBuf::from(name)
    })
}

/// Size of the database plus its write-ahead log.
pub(crate) fn stored_size(path: &Path) -> io::Result<u64> {
    let mut size = fs::metadata(path)?.len();
    let mut wal = OsString::from(path.as_os_str());
    wal.push("-wal");
    match fs::metadata(PathBuf::from(wal)) {
        Ok(metadata) => size = size.saturating_add(metadata.len()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    Ok(size)
}

fn open(path: &Path, read_only: bool) -> Result<Connection, CookieError> {
    if !sqlite::is_sqlite(path).map_err(CookieError::Io)? {
        return Err(CookieError::NotCookieDatabase);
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

/// The cookie table and host column of an open database.
fn cookie_table(connection: &Connection) -> Result<(&'static str, &'static str), CookieError> {
    for (table, column) in TABLES {
        if connection.table_exists(None, table)? {
            return Ok((table, column));
        }
    }
    Err(CookieError::NotCookieDatabase)
}

/// Rows per stored host value.
fn host_rows(
    connection: &Connection,
    table: &str,
    column: &str,
) -> Result<BTreeMap<String, u64>, CookieError> {
    let mut statement = connection.prepare(&format!(
        "SELECT \"{column}\", count(*) FROM \"{table}\" GROUP BY \"{column}\""
    ))?;
    let rows = statement.query_map([], |row| {
        let host: Option<String> = row.get(0)?;
        let count: i64 = row.get(1)?;
        Ok((host.unwrap_or_default(), u64::try_from(count).unwrap_or(0)))
    })?;
    let mut hosts = BTreeMap::new();
    for row in rows {
        let (host, count) = row?;
        hosts.insert(host, count);
    }
    Ok(hosts)
}

/// Removes the cookies of hosts not kept by `keep` (which must not be empty)
/// and returns the bytes given back. A dry run estimates them from the share
/// of rows that would go.
pub(crate) fn clean(path: &Path, keep: &KeepList, dry_run: bool) -> Result<u64, CookieError> {
    let before = stored_size(path).map_err(CookieError::Io)?;
    let connection = open(path, dry_run)?;
    let (table, column) = cookie_table(&connection)?;
    let rows = host_rows(&connection, table, column)?;
    let total: u64 = rows.values().sum();
    let doomed: Vec<(&String, u64)> = rows
        .iter()
        .filter(|(host, _)| !keep.keeps(host))
        .map(|(host, count)| (host, *count))
        .collect();
    let removed: u64 = doomed.iter().map(|(_, count)| count).sum();

    if dry_run {
        if total == 0 {
            return Ok(0);
        }
        let estimate = u128::from(before) * u128::from(removed) / u128::from(total);
        return Ok(u64::try_from(estimate).unwrap_or(u64::MAX));
    }
    if removed == 0 {
        return Ok(0);
    }

    let mut connection = connection;
    let transaction = connection.transaction()?;
    {
        let mut delete =
            transaction.prepare(&format!("DELETE FROM \"{table}\" WHERE \"{column}\" IS ?1"))?;
        for (host, _) in &doomed {
            delete.execute([host.as_str()])?;
        }
    }
    transaction.commit()?;
    connection.execute_batch("VACUUM")?;
    connection
        .close()
        .map_err(|(_, error)| CookieError::from(error))?;

    let after = stored_size(path).map_err(CookieError::Io)?;
    Ok(before.saturating_sub(after))
}

/// Distinct cookie hosts found in cookie databases.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CookieHosts {
    /// Normalized hosts (lower case, no leading dot).
    pub hosts: BTreeSet<String>,
    /// Databases that could not be read, with the reason.
    pub errors: Vec<(PathBuf, String)>,
}

/// Lists the distinct cookie hosts of `paths`, read-only.
pub fn cookie_hosts<'p>(paths: impl IntoIterator<Item = &'p Path>) -> CookieHosts {
    let mut found = CookieHosts::default();
    for path in paths {
        let read = || -> Result<BTreeMap<String, u64>, CookieError> {
            let connection = open(path, true)?;
            let (table, column) = cookie_table(&connection)?;
            host_rows(&connection, table, column)
        };
        match read() {
            Ok(rows) => found
                .hosts
                .extend(rows.keys().filter_map(|host| normalize_domain(host).ok())),
            Err(error) => found.errors.push((path.to_path_buf(), describe(&error))),
        }
    }
    found
}

fn describe(error: &CookieError) -> String {
    match error {
        CookieError::NotCookieDatabase => "not a cookie database".to_owned(),
        CookieError::Busy => "the database is in use".to_owned(),
        CookieError::Io(error) => error.to_string(),
        CookieError::Sqlite(message) => message.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::{CookieError, clean, cookie_hosts, side_files};
    use flushr_core::cookies::KeepList;
    use rusqlite::Connection;
    use std::path::Path;

    fn chromium(path: &Path, hosts: &[&str]) {
        let connection = Connection::open(path).unwrap();
        connection
            .execute_batch("CREATE TABLE cookies(host_key TEXT, name TEXT, value BLOB)")
            .unwrap();
        for host in hosts {
            connection
                .execute(
                    "INSERT INTO cookies VALUES (?1, 'n', zeroblob(2048))",
                    [host],
                )
                .unwrap();
        }
    }

    fn hosts(path: &Path) -> Vec<String> {
        let connection = Connection::open(path).unwrap();
        let mut statement = connection
            .prepare("SELECT host_key FROM cookies ORDER BY host_key")
            .unwrap();
        statement
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    #[test]
    fn only_hosts_not_kept_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cookies");
        chromium(
            &path,
            &[
                ".github.com",
                "api.github.com",
                "ads.example",
                "ads.example",
            ],
        );
        let keep = KeepList::from_domains(["github.com"]).unwrap();
        clean(&path, &keep, false).unwrap();
        assert_eq!(hosts(&path), [".github.com", "api.github.com"]);
    }

    #[test]
    fn dry_run_estimates_and_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cookies");
        chromium(&path, &["a.example", "b.example", "c.example", "keep.org"]);
        let size = std::fs::metadata(&path).unwrap().len();
        let keep = KeepList::from_domains(["keep.org"]).unwrap();
        let estimate = clean(&path, &keep, true).unwrap();
        assert_eq!(estimate, size * 3 / 4);
        assert_eq!(hosts(&path).len(), 4);
    }

    #[test]
    fn unknown_schemas_are_not_cookie_databases() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Other");
        Connection::open(&path)
            .unwrap()
            .execute_batch("CREATE TABLE t(x)")
            .unwrap();
        let keep = KeepList::from_domains(["keep.org"]).unwrap();
        assert!(matches!(
            clean(&path, &keep, false),
            Err(CookieError::NotCookieDatabase)
        ));
        let text = dir.path().join("text");
        std::fs::write(&text, "not a database at all").unwrap();
        assert!(matches!(
            clean(&text, &keep, false),
            Err(CookieError::NotCookieDatabase)
        ));
    }

    #[test]
    fn hosts_are_listed_normalized() {
        let dir = tempfile::tempdir().unwrap();
        let chrome = dir.path().join("Cookies");
        chromium(&chrome, &[".GitHub.com", "ads.example"]);
        let firefox = dir.path().join("cookies.sqlite");
        Connection::open(&firefox)
            .unwrap()
            .execute_batch(
                "CREATE TABLE moz_cookies(host TEXT); INSERT INTO moz_cookies VALUES ('.mozilla.org');",
            )
            .unwrap();
        let missing = dir.path().join("missing");
        let found = cookie_hosts([chrome.as_path(), firefox.as_path(), missing.as_path()]);
        assert_eq!(
            found.hosts.into_iter().collect::<Vec<_>>(),
            ["ads.example", "github.com", "mozilla.org"]
        );
        assert_eq!(found.errors.len(), 1);
    }

    #[test]
    fn side_files_are_named_after_the_database() {
        let names: Vec<_> = side_files(Path::new(r"C:\p\Cookies")).collect();
        assert_eq!(
            names,
            [
                Path::new(r"C:\p\Cookies-wal"),
                Path::new(r"C:\p\Cookies-shm")
            ]
        );
    }
}
