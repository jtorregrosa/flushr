# app-logging Specification

## Purpose
Keeps a local log file of what the desktop app did, so a flush can be audited afterwards. The log never leaves the machine.

## Requirements

### Requirement: The app keeps a local log file
The desktop app SHALL write its log to files in the `logs` folder of its local data folder (by default `%LOCALAPPDATA%\jtorregrosa\flushr\data\logs`), named `flushr.YYYY-MM-DD.log`, starting a new file each day and keeping at most the 7 newest. The log SHALL never be sent anywhere. When the folder cannot be created the app SHALL start anyway without a log file.

#### Scenario: First start
- **GIVEN** the logs folder does not exist
- **WHEN** the app starts
- **THEN** the folder is created and today's file holds a line with the flushr version

#### Scenario: Old files are removed
- **GIVEN** the logs folder holds log files for 10 different days
- **WHEN** the app starts a new log file
- **THEN** at most the 7 newest log files remain

#### Scenario: Folder cannot be created
- **GIVEN** the data folder is read-only
- **WHEN** the app starts
- **THEN** the window opens as usual and no log file is written

### Requirement: Log level follows the Debug log setting
The log SHALL record messages at `info` and above while `advanced.debug_log` is off, and also flushr's `debug` messages while it is on. Changing the setting SHALL apply to the next message, without a restart. When the `RUST_LOG` environment variable is set, it SHALL decide the level instead.

#### Scenario: Turning debug on
- **GIVEN** the app runs with *Debug log* off
- **WHEN** the owner turns *Debug log* on and flushes
- **THEN** the log holds the flush's `debug` messages, without restarting the app

#### Scenario: Default level
- **GIVEN** *Debug log* is off
- **WHEN** a flush runs
- **THEN** the log holds its `info` messages and no `debug` messages

### Requirement: A flush is recorded at info level
Every flush and dry run SHALL record at `info`: its start (mode, number of options, planned bytes and items), each planned option with its planned bytes and items, each source left out because its application runs with the reason, each option's result (bytes freed, items removed, items skipped counted by reason, items that failed counted by error) and its end (bytes freed, items removed, skipped, failed, protected items refused, whether it was cancelled, duration).

#### Scenario: Real flush
- **WHEN** a flush of two options finishes, one of them with an item in use
- **THEN** the log holds the start line, a line per option with freed bytes and removed items, the in-use skip counted under its option, and an end line with the totals

#### Scenario: Running application
- **GIVEN** Chrome is running
- **WHEN** a flush includes Chrome
- **THEN** the log records that Chrome was left out and why

### Requirement: The log never holds file contents and keeps paths for debug
The log SHALL never record the contents of a file, registry value or cookie. Item paths and registry keys SHALL appear only in `debug` messages: each item skipped, failed or refused during a flush is recorded at `debug` with its path and reason.

#### Scenario: Failed item at info level
- **GIVEN** *Debug log* is off
- **WHEN** a file cannot be removed because access is denied
- **THEN** the log counts the failure under its option without naming the file

#### Scenario: Failed item at debug level
- **GIVEN** *Debug log* is on
- **WHEN** a file cannot be removed because access is denied
- **THEN** the log names the file and the reason
