## MODIFIED Requirements

### Requirement: Commands not yet available are skipped
Items whose operation is a modify command other than `sqlite.vacuum` and `cookie` SHALL be skipped as not available yet, without touching them.

#### Scenario: Cookie command
- **WHEN** a selected option plans an item with the `cookie` command
- **THEN** the item is not skipped as not available; it follows the keep-list rules

#### Scenario: JSON command
- **WHEN** a selected option plans an item with the `json` command
- **THEN** the item is skipped as not available and the file is unchanged

## ADDED Requirements

### Requirement: Cookies fail safe when the keep list is unreadable
When the keep list given to the flush could not be read, every `cookie` item SHALL fail with a reason saying so and its file SHALL be unchanged, while other items still run.

#### Scenario: Unreadable keep list
- **WHEN** the keep list failed to load and a cookie item is flushed
- **THEN** the item fails as keep list unreadable and the database is unchanged

### Requirement: Cookies are deleted when nothing is kept
When the keep list is empty, a `cookie` item SHALL delete the cookie database together with its `-wal` and `-shm` files, and the freed bytes SHALL be their sizes.

#### Scenario: Empty keep list
- **WHEN** the keep list is empty and a cookie database with a `-wal` file is flushed
- **THEN** both files are deleted and the freed bytes are their sizes

### Requirement: Only cookies of hosts not kept are removed
When the keep list is not empty, a `cookie` item SHALL delete the rows of hosts that are not kept from the `cookies` table (`host_key`) or the `moz_cookies` table (`host`) and then vacuum the database; the freed bytes SHALL be the size reduction of the database and its `-wal` file.

#### Scenario: Kept host survives
- **WHEN** the list contains `github.com` and a Chromium database holds rows for `.github.com`, `api.github.com` and `ads.example`
- **THEN** only the `ads.example` rows are deleted

### Requirement: Unknown or locked cookie databases are left alone
When the keep list is not empty, a cookie item that is not an SQLite database or has neither cookie table SHALL be skipped as not a cookie database and left unchanged. A database locked by another process SHALL be skipped as in use.

#### Scenario: Unknown schema
- **WHEN** a cookie item is an SQLite database without a `cookies` or `moz_cookies` table and the keep list is not empty
- **THEN** it is skipped as not a cookie database and its content is unchanged

### Requirement: Cookie dry run estimates without writing
In a dry run a cookie item SHALL NOT be modified. With an empty or unreadable list it SHALL be reported like a real run without acting; otherwise the estimated bytes SHALL be the database size times the share of rows that would be deleted.

#### Scenario: Dry run with a keep list
- **WHEN** a dry run meets a database where 3 of 4 rows would be deleted
- **THEN** the database is unchanged and the estimate is three quarters of its size
