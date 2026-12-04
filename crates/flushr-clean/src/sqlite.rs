//! `sqlite.vacuum`: compacts a SQLite database in place.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags};

const HEADER: &[u8; 16] = b"SQLite format 3\0";
pub(crate) const BUSY_TIMEOUT: Duration = Duration::from_millis(250);

/// Why a vacuum did not run.
#[derive(Debug)]
pub(crate) enum VacuumError {
    /// The file is not a SQLite database.
    NotSqlite,
    /// Another program holds the database.
    Busy,
    /// Reading the file failed.
    Io(io::Error),
    /// SQLite reported another error.
    Sqlite(String),
}

/// Whether the file starts with the SQLite header.
pub(crate) fn is_sqlite(path: &Path) -> io::Result<bool> {
    let mut header = [0_u8; 16];
    let mut file = File::open(path)?;
    match file.read_exact(&mut header) {
        Ok(()) => Ok(&header == HEADER),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(error),
    }
}

/// Vacuums the database and returns the bytes it gave back.
pub(crate) fn vacuum(path: &Path) -> Result<u64, VacuumError> {
    if !is_sqlite(path).map_err(VacuumError::Io)? {
        return Err(VacuumError::NotSqlite);
    }
    let before = std::fs::metadata(path).map_err(VacuumError::Io)?.len();
    let run = || -> rusqlite::Result<()> {
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        connection.busy_timeout(BUSY_TIMEOUT)?;
        connection.execute_batch("VACUUM")?;
        connection.close().map_err(|(_, error)| error)
    };
    if let Err(error) = run() {
        return Err(match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => VacuumError::Busy,
            _ => VacuumError::Sqlite(error.to_string()),
        });
    }
    let after = std::fs::metadata(path).map_err(VacuumError::Io)?.len();
    Ok(before.saturating_sub(after))
}

#[cfg(test)]
mod tests {
    use super::{VacuumError, is_sqlite, vacuum};
    use rusqlite::Connection;

    #[test]
    fn vacuum_shrinks_a_database_with_free_pages() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data.sqlite");
        {
            let connection = Connection::open(&path).unwrap();
            connection
                .execute_batch(
                    "CREATE TABLE t(x BLOB);
                     WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 200)
                     INSERT INTO t SELECT zeroblob(4096) FROM n;
                     DELETE FROM t;",
                )
                .unwrap();
        }
        assert!(is_sqlite(&path).unwrap());
        let freed = vacuum(&path).unwrap();
        assert!(freed > 0, "freed {freed}");
        let connection = Connection::open(&path).unwrap();
        let count: i64 = connection
            .query_row("SELECT count(*) FROM t", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn text_files_are_not_vacuumed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.txt");
        std::fs::write(&path, "plain text that is long enough").unwrap();
        assert!(matches!(vacuum(&path), Err(VacuumError::NotSqlite)));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "plain text that is long enough"
        );
        std::fs::write(&path, "short").unwrap();
        assert!(!is_sqlite(&path).unwrap());
    }
}
