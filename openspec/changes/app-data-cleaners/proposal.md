# Proposal

## Why

Several shipped CleanerML options edit application data in place instead of deleting files: they remove keys from Chromium's `Preferences`, entries from VLC's `vlc-qt-interface.ini`, history items from LibreOffice's `registrymodifications.xcu`, rows from browser SQLite databases, and tell Explorer to refresh after registry edits. Today these options are either marked unsupported (`json`, `ini`, `office_registrymodifications`, `win.shell.change.notify`) or planned but skipped at flush time (`chrome.*`, `mozilla.*`). As a result Chrome's cache and history options, VLC's recent media and Explorer's recent lists cannot be cleaned, and the Chromium-family `cache` options stay off. Issue #25 closes that gap.

## What Changes

- The rule model keeps the parameters of app-data actions: `json` keeps its `address`, `ini` keeps `section` and optional `parameter`, `office_registrymodifications` becomes its own kind, and `win.shell.change.notify` becomes a native command (pathless, run through the existing native operations).
- These commands leave the unsupported list. `process` and `process.terminate` stay unsupported: flushr never ends processes.
- The flush engine edits files in place:
  - `json`: removes the addressed key (`*` matches every key at a level) and rewrites the file only when something changed.
  - `ini`: removes a whole section or one parameter, keeping comments, other lines, line endings and a byte order mark.
  - `office_registrymodifications`: removes every `<item>` whose `oor:path` starts with `/org.openoffice.Office.Histories/Histories/`; files with a document type declaration are left alone.
  - SQLite row cleaners `chrome.autofill`, `chrome.databases_db`, `chrome.favicons`, `chrome.history`, `chrome.keywords`, `mozilla.favicons`, `mozilla.url.history`: delete history rows while keeping bookmarked pages, as BleachBit does, in one transaction followed by `VACUUM`.
  - `win.shell.change.notify`: asks the shell to refresh (`SHChangeNotify(SHCNE_ASSOCCHANGED)`).
- Text files are replaced atomically (temporary file in the same folder, then rename). Files that are not in the expected format are skipped as unrecognized and left unchanged. Freed bytes are the size reduction. A dry run checks that each file is recognized and changes nothing.
- The catalog marks the affected options as supported; untagged ones (for example `google_chrome/cache`) become on by default.

## Capabilities

### New Capabilities
- `app-data-cleaners`: in-place editing of application data files (JSON, INI, LibreOffice registry, browser SQLite databases) and the shell refresh notification.

### Modified Capabilities
- `flush-engine`: "Commands not yet available are skipped" no longer covers the app-data commands.
- `source-catalog`: "Safe defaults" scenario for Chrome changes now that `google_chrome/cache` is supported.

## Impact

- `flushr-core`: `ActionKind::Json { address }`, `ActionKind::Ini { section, parameter }`, `ActionKind::OfficeRegistryModifications`, `NativeCommand::ShellChangeNotify`; shorter `UNSUPPORTED_COMMANDS`.
- `flushr-cleanerml`: converter reads `address`, `section`, `parameter`; snapshot of shipped rules changes (fewer unsupported markers).
- `flushr-clean`: new `app_data` module (json, ini, office, chromium, mozilla), shared atomic replace helper, new skip reason `Unrecognized`, `SHChangeNotify` in the OS layer (`Win32_UI_Shell` already enabled), `quick-xml` and `serde_json` dependencies.
- Workspace: `serde_json` gains the `preserve_order` feature so rewritten JSON keeps its key order.
- Tests: fixtures only; real browsers' files are never touched by tests. The Windows Sandbox run gains a Chromium-style profile check.
- Known corpus limitation: LibreOffice's Windows paths are written `$APPDATA\...` (a Unix-style variable) in the vendored rules, so they do not resolve; OpenOffice's paths do.
