# Design

## Context

The scanner already turns every non-`delete` file action into an item with `Operation::Modify { command }` and zero bytes, and the flush engine dispatches modify items by command (`cookie`, `sqlite.vacuum`, everything else skipped as not available). Native pathless commands (`flushr.recycle_bin`, …) flow through `NativeProbe` at scan time and `NativeOps` at flush time. Running applications already block their whole source before anything is touched, so editing a browser's files never races the browser itself. BleachBit's `FileUtilities.py` (`clean_json`, `clean_ini`, `delete_office_registrymodifications`) and `Special.py` (SQL for Chrome and Firefox) define the behaviour we port.

## Goals / Non-Goals

**Goals:**
- Execute every remaining CleanerML command used by Windows rules except `process` / `process.terminate`.
- Never corrupt a file: unrecognized files are left alone, text files are replaced atomically, SQLite edits are transactional.
- Same plan for dry run and real run.

**Non-Goals:**
- Ending processes (`process`, `process.terminate` stay unsupported; `windows_explorer/thumbnails` stays unsupported).
- Estimating freed bytes in a dry run (reported as zero for app-data items).
- Fixing the vendored LibreOffice paths (`$APPDATA\...`); they are skipped as Unix-style, as today.
- Secure overwrite of deleted rows (`PRAGMA secure_delete`) — shredding is out of scope.

## Decisions

### D1. Model
`ActionKind` gains `Json { address: String }`, `Ini { section: String, parameter: Option<String> }` and `OfficeRegistryModifications`; `NativeCommand` gains `ShellChangeNotify` with command name `win.shell.change.notify` (not `flushr.*`, the CleanerML name is kept). `ActionKind::from_command` takes the action's attributes through a small `CommandAttrs` view (`name`, `address`, `section`, `parameter`) instead of only `name`, returning a `CommandError::MissingAttribute` for a missing `address`/`section`. The converter reports that as `MissingAttribute`. These four commands are removed from `UNSUPPORTED_COMMANDS`. `command()` still returns the CleanerML names, so scan items carry `Modify { command: "json" }` etc.

Alternative considered: keep `Unsupported { command }` and read raw attributes at flush time. Rejected: the scan item would have no way to carry the address.

### D2. Carrying parameters to the flush
Items only carry `Operation::Modify { command }`, but the flush needs the address/section. `flushr_scan::Operation` gains a variant `Edit(Edit)` where `Edit` is `Json { address }`, `Ini { section, parameter }`, `OfficeRegistryModifications`, and the SQLite row cleaners stay `Modify { command }` (they need no parameters). `Edit::command()` gives the CleanerML name for display and JSON output (`{"kind":"edit","command":"json",...}`). Plan deduplication stays on the target path, so two JSON addresses on the same file are distinct items: identity for `Edit` items becomes `path + command + parameters`.

### D3. Atomic replace
`app_data::replace(path, bytes)` writes `<name>.flushr-<pid>.tmp` in the same folder (`create_new`), flushes and syncs it, then `std::fs::rename` over the original (`MoveFileExW(MOVEFILE_REPLACE_EXISTING)` on Windows). On any error the temporary file is removed. A read-only original makes the rename fail with access denied, which is reported, not forced. Before editing, the item is re-validated as for deletion (kind unchanged, no linked ancestor).

### D4. JSON
`serde_json` with `preserve_order` (workspace-wide feature) keeps key order. Input may start with a BOM (stripped). Recursive removal on `Value::Object`; `*` iterates all values. The output is compact (`to_vec`), as Chromium writes it. Unparsable / non-UTF-8 → `SkipReason::Unrecognized`.

### D5. INI
A line editor instead of a parser: lines are split with their terminators kept; `[name]` (trimmed) starts a section; a parameter line is `key = value` or `key : value` with the key compared case-insensitively after trimming (Python's `RawConfigParser` lower-cases option names). Section removal drops the header and every line until the next header. A BOM is kept. Non-UTF-8 → unrecognized. No other normalisation, so untouched files round-trip byte for byte.

### D6. LibreOffice registry
`quick-xml` event reader over the original text, tracking depth. A `DocType` event or a reader error → unrecognized. For each depth-1 `<item>` start (or empty) tag, read `oor:path`; when it starts with the history prefix, record the byte range from the tag start to the matching end (including trailing whitespace up to the next `<`, so no blank lines are left). The output is the original text minus those ranges.

### D7. SQLite row cleaners
`app_data::sql` opens the database read-write with the existing busy timeout, checks the header (`NotSqlite` → unrecognized), checks the main table, runs the statements in one transaction, commits, then `VACUUM`. `BUSY`/`LOCKED` → `InUse`. Freed = size of db + `-wal` before minus after (saturating). Main tables: `chrome.autofill` → any autofill table (none → unrecognized), `chrome.databases_db` → `Databases`, `chrome.favicons` → `icon_mapping`, `chrome.history` → `urls`, `chrome.keywords` → `keywords`, `mozilla.url.history` → `moz_places`, `mozilla.favicons` → `moz_icons`.
- Sibling inputs: `chrome.history` reads `Bookmarks` (JSON, roots → recursive `children`, `type == "url"` → `url`); unreadable or missing Bookmarks means no bookmarks. `chrome.favicons` attaches sibling `History` read-only (`ATTACH DATABASE 'file:…?mode=ro' AS h` with URI open flags) when it exists. `mozilla.favicons` attaches sibling `places.sqlite` read-only when it exists; otherwise nothing is bookmarked. Bookmarked URLs are passed as a temporary table to avoid huge `IN (...)` lists.
- Firefox favicon domains (`scheme://host`) are computed in Rust from `icon_url` (strip `fake-favicon-uri:`), deleting unmapped icons whose domain is not a bookmarked domain.
- Statements follow BleachBit's `Special.py` (Chrome version ≥ 28 schema, Firefox current schema), skipping optional tables that do not exist.

### D8. Shell notification
`NativeCommand::ShellChangeNotify`: `SystemNative` probes `Some(0)` (always available) and runs `SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, null, null)`. Native item deduplication already plans it once per flush. It is untagged, so it adds no risk; in `windows_explorer/mru` it runs in action order after the first registry deletions, which is good enough for Explorer to drop cached lists.

### D9. Skip reason
New `SkipReason::Unrecognized` (`"unrecognized"`): the file exists but is not in the format the command expects (invalid JSON, non-UTF-8 INI, DTD in XCU, SQLite without the main table). `NotSqlite` stays for `sqlite.vacuum` and is mapped to `Unrecognized` for row cleaners.

### D10. Tests
Fixtures created in temp dirs: JSON/INI/XCU text, SQLite databases built with the minimal schema each command needs (`rusqlite` in tests). Integration tests run through scan → plan → flush with inline CleanerML. CLI tests update the unsupported option examples to `windows_explorer/thumbnails`. The sandbox script adds a fake Chrome profile (`Preferences`, `History` + `Bookmarks`) under `%LocalAppData%\Google\Chrome\User Data\Default` and checks the edit.

## Risks / Trade-offs

- [Browser schema drift] → missing optional tables are ignored; missing main table skips the item; statements are plain `DELETE`/`UPDATE` that fail loudly (item fails, others continue).
- [Defaults widen: `*/cache` of Chromium browsers and `*/history` become on by default] → matches the catalog rule (untagged = safe); the browser must be closed or the source is blocked.
- [JSON formatting changes (compact output)] → Chromium rewrites the file itself on next start; key order is preserved.
- [D2 adds a new `Operation` variant] → touches matches in scan, clean and CLI; covered by the compiler.
