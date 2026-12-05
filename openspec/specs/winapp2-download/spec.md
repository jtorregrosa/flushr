# winapp2-download Specification

## Purpose
Fetch, store and keep current the community winapp2.ini file behind the *Community cleaners* setting, and add its sources to the list when the setting is on.

## Requirements

### Requirement: Downloads are explicit and HTTPS only
The file SHALL be downloaded only on an explicit update request, from `https://raw.githubusercontent.com/MoscaDotTo/Winapp2/master/Winapp2.ini` unless another URL is given. Plain HTTP SHALL be refused except to a loopback host. A download SHALL time out after 30 seconds, follow at most 3 redirects and stop with an error after `MAX_FILE_BYTES`.

#### Scenario: Plain HTTP refused
- **WHEN** an update is requested from `http://example.com/Winapp2.ini`
- **THEN** it fails without connecting and the stored file is unchanged

#### Scenario: Oversized response
- **WHEN** the server sends more than `MAX_FILE_BYTES`
- **THEN** the update fails naming the limit and the stored file is unchanged

### Requirement: Only a valid file replaces the stored one
A downloaded file SHALL replace the stored one only when it is UTF-8, has a `; Version:` header and loads at least one community source. Otherwise the update SHALL fail and the last good file SHALL be kept. A file with the stored version SHALL be reported as up to date without rewriting anything.

#### Scenario: Not winapp2
- **WHEN** the server answers with an HTML page
- **THEN** the update fails with "does not look like winapp2.ini" and the previous file and metadata remain

#### Scenario: Same version
- **WHEN** the downloaded file has the stored version
- **THEN** the update reports "up to date" and the download time is unchanged

### Requirement: The stored file carries its metadata
The file SHALL be stored as `community\Winapp2.ini` in the per-user data folder (`FLUSHR_DATA_DIR` overrides it) with `community\winapp2.json` holding the version, download time in seconds since the Unix epoch, source URL and size. Both SHALL be written atomically. A weekly check SHALL be due when the download is older than seven days.

#### Scenario: First update
- **WHEN** an update succeeds with version `261121`
- **THEN** both files exist and the metadata names version `261121` and the URL

#### Scenario: Check due
- **WHEN** the stored download is eight days old
- **THEN** status reports a check as due

### Requirement: Community sources follow the setting
When `updates.community_cleaners` is on and a stored file exists, scan, catalog and flush SHALL add its sources as community sources. Load issues of the stored file SHALL be reported as a warning and SHALL NOT change the exit status. When the setting is off the stored file SHALL be ignored and kept. `--winapp2 <FILE>` SHALL take the place of the stored file.

#### Scenario: Setting on
- **WHEN** the setting is on and a stored file defines `winapp2_fixture_browser`
- **THEN** `flushr catalog --json` lists it as a community source

#### Scenario: Setting off
- **WHEN** the setting is off
- **THEN** no `winapp2_` source is listed and the stored file still exists

### Requirement: Command-line access
`flushr community` (or `community status`) SHALL show whether the setting is on, the stored version, its age, whether a check is due and the attribution "Community cleaners from the winapp2 project, CC BY-SA 4.0", with `--json`. `flushr community update [--url <URL>]` SHALL update and exit 1 on failure. `flushr community remove` SHALL delete the stored file and metadata.

#### Scenario: Nothing stored
- **WHEN** `flushr community --json` runs with no stored file
- **THEN** it exits 0 and reports no version

#### Scenario: Failed update
- **WHEN** `flushr community update --url http://example.com/x` runs
- **THEN** it exits 1 with a message and stores nothing
