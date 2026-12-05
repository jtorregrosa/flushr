# app-data-cleaners Specification

## Purpose
Cleans application data that lives inside files other programs keep using — JSON settings, INI files, the LibreOffice registry and browser SQLite databases — by removing only the private entries, and asks Windows to refresh after registry clean-ups.

## Requirements

### Requirement: App-data actions keep their parameters
Loading rules SHALL keep the parameters of app-data actions: a `json` action its `address`, an `ini` action its `section` and optional `parameter`. A `json` action without `address` or an `ini` action without `section` SHALL drop its option and be reported. The commands `json`, `ini`, `office_registrymodifications` and `win.shell.change.notify` SHALL NOT be unsupported.

#### Scenario: JSON address kept
- **WHEN** an option contains `<action command="json" search="file" path="$$profile$$/Preferences" address="net/http_server_properties/servers"/>`
- **THEN** the loaded action is a JSON edit of that file with address `net/http_server_properties/servers`

#### Scenario: Missing section
- **WHEN** an `ini` action has no `section` attribute
- **THEN** its option is dropped and the report names the missing attribute

#### Scenario: Chrome cache is supported
- **WHEN** the shipped rules are loaded
- **THEN** option `google_chrome/cache` has no unsupported action and `windows_explorer/thumbnails` still does

### Requirement: Edits never damage the file
An app-data edit SHALL leave the file unchanged when it is not in the expected format, reporting the item as skipped because the file is unrecognized. A changed text file SHALL be written to a temporary file in the same folder and then replace the original, so the file is either the old or the new version. A file SHALL NOT be rewritten when nothing matched. Freed bytes SHALL be the reduction in size.

#### Scenario: Invalid JSON
- **WHEN** a `json` item points at a file that is not valid UTF-8 JSON
- **THEN** the item is skipped as unrecognized and the file is unchanged

#### Scenario: Nothing to remove
- **WHEN** the addressed key does not exist
- **THEN** the file is not rewritten and the item frees zero bytes

#### Scenario: Dry run
- **WHEN** a dry run includes app-data items
- **THEN** each file is checked for its format, no file changes, and recognized items report zero freed bytes

### Requirement: JSON keys are removed by address
A `json` edit SHALL split the address on `/`, descend through objects, and remove the last key. A `*` segment SHALL match every key at that level. Other content and the order of the remaining keys SHALL be preserved. A byte order mark SHALL be accepted.

#### Scenario: Nested key
- **WHEN** `Preferences` is `{"net":{"http_server_properties":{"servers":[1],"version":5}},"a":1}` and the address is `net/http_server_properties/servers`
- **THEN** the file becomes `{"net":{"http_server_properties":{"version":5}},"a":1}`

#### Scenario: Wildcard
- **WHEN** `Local State` has `profile.info_cache` entries `Default` and `Profile 1`, each with `gaia_name`, and the address is `profile/info_cache/*/gaia_name`
- **THEN** `gaia_name` is removed from both entries and nothing else changes

### Requirement: INI sections and parameters are removed
An `ini` edit SHALL remove the whole section when no parameter is given, or every line of that parameter within the section. Section names SHALL match exactly; parameter names SHALL match case-insensitively. Comments, other lines, line endings and a byte order mark SHALL be preserved.

#### Scenario: Remove parameter
- **WHEN** `vlc-qt-interface.ini` has section `[General]` with `filedialog-path=C:\Videos` and `geometry=abc`, and the action names section `General` parameter `filedialog-path`
- **THEN** only the `filedialog-path` line is removed

#### Scenario: Remove section
- **WHEN** the action names section `RecentsMRL` without a parameter
- **THEN** the `[RecentsMRL]` header and all its lines are removed and the next section is kept

### Requirement: LibreOffice history is removed
An `office_registrymodifications` edit SHALL remove every top-level `<item>` element whose `oor:path` starts with `/org.openoffice.Office.Histories/Histories/` and keep the rest of the document byte for byte. A document with a document type declaration or that is not well-formed SHALL be left unchanged and reported as unrecognized.

#### Scenario: History items
- **WHEN** `registrymodifications.xcu` holds two history items and one `/org.openoffice.Office.Common/Misc` item
- **THEN** the two history items are removed and the other item is unchanged

### Requirement: Browser databases lose history rows only
The SQLite row cleaners SHALL delete rows inside one transaction and then compact the database. Bookmarked pages SHALL be kept. A database missing its main table SHALL be skipped as unrecognized; optional tables that are missing SHALL be ignored. A locked database SHALL be skipped as in use.

#### Scenario: Chromium history keeps bookmarks
- **WHEN** a `chrome.history` item's `History` database has URLs `a.example` and `b.example`, visits for both, and the sibling `Bookmarks` file bookmarks `b.example`
- **THEN** `a.example` and every visit are removed, `b.example` stays with its counts reset to zero

#### Scenario: Chromium autofill and keywords
- **WHEN** `chrome.autofill` and `chrome.keywords` items point at a `Web Data` database
- **THEN** autofill rows are removed, keywords created by the user are removed, and built-in keywords stay with their usage count reset

#### Scenario: Chromium favicons follow history
- **WHEN** a `chrome.favicons` item's sibling `History` keeps only bookmarked URLs
- **THEN** icon mappings for other pages and the icons no longer mapped are removed

#### Scenario: Web SQL databases
- **WHEN** a `chrome.databases_db` item's `Databases` table has origins `https_example.com_0` and `chrome-extension_abc_0`
- **THEN** only the `https_example.com_0` row is removed

#### Scenario: Firefox history keeps bookmarks
- **WHEN** a `mozilla.url.history` item's `places.sqlite` has two places, one bookmarked, with visits
- **THEN** the unbookmarked place and all visits are removed and the bookmarked place stays with its visit count reset

#### Scenario: Firefox favicons keep bookmarked sites
- **WHEN** a `mozilla.favicons` item's sibling `places.sqlite` bookmarks `https://b.example/`
- **THEN** icons of pages that are not bookmarked are removed, except icons on the bookmarked site's domain

#### Scenario: Unknown database
- **WHEN** a `chrome.history` item points at a SQLite database without a `urls` table
- **THEN** the item is skipped as unrecognized and the database is unchanged

### Requirement: Explorer is told to refresh
A `win.shell.change.notify` action SHALL plan one native item per flush and, when native operations are supplied, notify the shell that associations changed. Without native operations the item SHALL be skipped as not available.

#### Scenario: Explorer MRU
- **WHEN** `windows_explorer/mru` is flushed with native operations
- **THEN** its registry items are deleted and the shell refresh notification is sent once
