## Context

`flushr-settings` already validates, saves and recovers `settings.toml`, and keeps the cookies keep list in its own file. `flushr-app` holds a `State` with the settings, the catalog and the scan. The UI is one screen driven by `CleanView`. The Settings screen is one scrolling page (Figma 1280x1800) with controls that apply at once.

## Goals / Non-Goals

**Goals**
- Every setting in the Figma screen is editable and saved immediately.
- The keep list and custom locations use the same validation as the CLI.
- Native file and folder pickers without exposing a JavaScript dialog API.

**Non-Goals**
- No Save button, no undo stack (removing a list entry is reversible by adding it again).
- No update download, no language packs.

## Decisions

### D1. A separate `SettingsView`, not more fields on `CleanView`
The Clean view is rebuilt on every scan step; settings change rarely. `get_settings` returns a `SettingsView` and each change command returns the new one. `CleanView` keeps only the fields it already reads (theme, units, confirm).

### D2. One generic `set_setting(key, value)`
`Settings::set` already validates keys and values, so the IPC surface stays small and cannot drift from the file format. After a change the state refreshes what depends on it: units and theme show on the next `CleanView`; `cleaning.custom_locations` and `updates.community_cleaners` rebuild rules and catalog and start a rescan; `cleaning.expert` and `cleaning.only_installed` only change what the Clean view lists and flushes. Errors are returned as messages and the previous value stays.

### D3. Keep list and locations have their own commands
`add_site`/`remove_site` edit the `KeepList` through `flushr-core` (normalised domain, subdomains covered) and save it. `add_location`/`remove_location` go through `Settings::set` with the whole list so normalisation and the absolute-path rule stay in one place. A location inside a protected place is kept but shown with the note *Protected*: the flush engine refuses it whatever the mode.

### D4. Cookie hosts for the picker come from the databases
`list_cookie_hosts` finds the cookie databases with the scanner (options with a cookie action), reads each one read-only with `cookie_hosts` and returns each host with the browsers it was seen in and whether it is already kept. It runs on a worker thread; the UI shows the list when it arrives. Unreadable databases are skipped.

### D5. Native pickers from Rust
`pick_location(kind)` opens the folder or file dialog from Rust with `tauri-plugin-dialog` on a worker thread (the blocking calls must not run on the main thread) and returns the chosen path or nothing. No dialog permission is added to the webview capabilities. The demo API returns a sample path.

### D6. Screen routing lives in the store
`ViewStore.screen` is `clean` or `settings`. `Ctrl ,` opens, `Esc` or *Back* returns; while the Clean view is flushing the screen can still be opened (it only edits settings), but the flush keeps running. The top bar action reads `Settings` or `Back`.

### D7. Controls are small and local
`SettingRow` (title, description, control slot), `Segmented` (radio group semantics), `Select` (a styled native `<select>`), `Toggle` (existing). Lists use receipt grammar: mono value, leader, mono note, remove button.

## Risks / Trade-offs

- A rescan after changing custom locations or community cleaners costs time; it only starts when the value really changed.
- Reading cookie databases while a browser is open can fail; the picker then lists fewer hosts and the manual entry still works.
- A dialog plugin adds a dependency; it is the supported Tauri way to open native pickers.
