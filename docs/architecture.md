# Architecture

flushr is a Cargo workspace (`crates/`) plus a Svelte UI (`ui/`) hosted by Tauri 2. The engine is plain Rust libraries; the desktop app and the CLI are thin hosts over the same engine.

## Crates

```mermaid
flowchart TD
  app["flushr-app<br/>Tauri host"] --> scan & clean & cleanerml & winapp2 & settings
  cli["flushr-cli<br/>clap host"] --> scan & clean & cleanerml & winapp2 & settings
  scan["flushr-scan<br/>measure (read-only)"] --> core
  clean["flushr-clean<br/>delete (OS layer)"] --> core
  cleanerml["flushr-cleanerml<br/>CleanerML rules"] --> core
  winapp2["flushr-winapp2<br/>winapp2.ini rules"] --> core
  settings["flushr-settings<br/>TOML settings"] --> core
  core["flushr-core<br/>domain, no I/O"]
```

| Crate | Responsibility | May depend on | I/O |
|---|---|---|---|
| `flushr-core` | Domain types: byte sizes, rule model, source catalog (categories, risk tags, safe defaults from the embedded `catalog.toml`), selections, `DeletionPlan`. Pure functions. | `serde`, `regex`, `thiserror`, `toml` | none |
| `flushr-cleanerml` | Parse the embedded CleanerML files into the core rule model. | core, `quick-xml` | none (data is embedded) |
| `flushr-winapp2` | Parse winapp2.ini (untrusted text) into the core rule model as community sources: grouping, stable `winapp2_` ids, dedupe against shipped cleaners, detection and exclusions. Downloads it over HTTPS on request (size-capped, validated before it replaces the stored copy) and stores it with its metadata in the app data folder. | core, `regex`, `thiserror`, `serde`, `serde_json`, `ureq` (native TLS) | network (explicit `update` only), app data folder |
| `flushr-scan` | Resolve variables, environment, globs and registry values; walk the file system (options and sub-folders in parallel, links never followed), or list folders from an in-memory index of each NTFS volume read once per scan from its master file table (records supplied by `flushr-clean`'s OS layer; anything the index cannot place is walked); list and measure what each option would affect. Its item lists feed the `DeletionPlan` built by `flush-engine`. Cancellable, streams progress. | core, `rayon`, `glob`, `crossbeam-channel`, `directories`, `winreg` | read-only |
| `flushr-clean` | Build a reviewable `DeletionPlan` from a scan and execute it: refuse protected locations, skip sources whose application is running, re-validate every item, delete files, folders, links and registry entries, vacuum SQLite, remove cookies except those of the domains to keep (failing safe when the keep list is unreadable), edit app data in place (JSON keys, INI sections, LibreOffice history, browser history rows in SQLite) with an atomic replace and leave unrecognized files untouched; dry run uses the same plan. Owns the Windows OS layer (elevation; NTFS file records for the scanner's volume index through `FSCTL_GET_NTFS_FILE_RECORD`; native System facilities: Recycle Bin, DNS cache, clipboard, Explorer refresh notification, which it supplies to the scanner as a probe and to the flusher as operations). | core, scan, `rayon`, `rusqlite`, `serde_json`, `quick-xml`, `sysinfo`, `winreg`, `windows-sys` | writes |
| `flushr-settings` | Load and save user settings in the roaming app-data folder (override with `FLUSHR_CONFIG_DIR`): `settings.toml` (versioned, every key has a safe default, single-key updates saved at once), `selections.json` (last selection per source) and the cookies to keep (`cookies-to-keep.json`); atomic writes; a damaged or newer file is moved to a timestamped `.bak` and the defaults are used. | core, `serde`, `toml`, `serde_json`, `directories` | settings file only |
| `flushr-app` | Tauri host: commands and events (typed with `tauri-specta`), view models for the UI, window and single-instance plugins, the process log (see *Log file*). | all engine crates, `tracing-subscriber`, `tracing-appender` | via engine; its own log file |
| `flushr-cli` | Command-line host for scripting and debugging (`flushr rules`, `scan`, `catalog`, `flush`, `cookies`, `settings`). | all engine crates | via engine |

Rules:

- Dependencies point **down** only. `flushr-core` depends on no other workspace crate.
- Only `flushr-clean` writes to disk (apart from settings). Only its OS layer may use `unsafe`.
- Hosts contain no business logic: they translate input into engine calls and engine output into view models.

## Data flow

```
rules (CleanerML, winapp2) ─► RuleSet ─► scan ─► Sources + sizes ─► user selection ─► DeletionPlan ─► clean ─► Receipt
                                           ▲                                                │
                                           └──────────────── rescan ◄──────────────────────┘
```

1. **Load rules** at startup (embedded, validated; see `openspec/specs/cleaner-rules`).
2. **Scan** automatically: each option's actions become a measured set of paths. Results stream to the UI as they arrive.
3. **Select**: the UI toggles sources and options; the core recomputes totals (pure, instant).
4. **Plan**: the selection is turned into a `DeletionPlan`, a concrete, reviewable list of operations. Dry run stops here.
5. **Flush**: `flushr-clean` executes the plan, reporting per-source progress; `Esc` cancels between operations.
6. **Rescan** to show what is left.

## UI ↔ backend

- The UI calls Rust only through Tauri commands generated into `ui/src/lib/bindings.ts` by `tauri-specta` (`cargo test -p flushr-app export_bindings`). Long operations report through typed events.
- Capabilities (`crates/flushr-app/capabilities/`) grant the webview the minimum: no file system, shell or HTTP plugins. The CSP only allows local content.
- The UI holds view state only. Domain state (rules, scan results, selection, settings) lives in Rust.

### Clean view

`flushr-app` builds everything the Clean view draws as one `CleanView` (`crates/flushr-app/src/view.rs`) from the catalog, the latest scan and the remembered selections: totals with sizes already formatted in the configured units, categories, rows with their derived switch, detail text, risk tags, notices, status line and progress. `build` is pure, so it is tested like any other engine code.

The view is replaced, never patched:

- `get_view` returns it; `start_scan` starts a background scan and returns the scanning state; `cancel_scan` stops it. Progress arrives as `ScanProgress` events, and a finished scan arrives as `ViewChanged`. The UI subscribes to both.
- `set_source`, `set_option` and `set_theme` change the selection or theme, save them, and return the new view.
- Release builds run as administrator (`requireAdministrator` manifest, ADR 0010). In unelevated development builds, `restart_elevated` relaunches the app as administrator with `--elevated-restart`.

Outside Tauri (`vite dev`, `vite preview`) `ui/src/lib/api` swaps the IPC layer for an in-memory demo that follows the same rules, so the UI and its browser tests need no backend. The Svelte components are tested with Vitest and Testing Library in jsdom; Playwright drives the demo through the three layouts against `vite preview`.

### Flushing

A flush is one more state of the same view. `flushr-app/src/flush.rs` (Tauri-free, like `scan`) takes a `FlushJob` built by `State::begin_flush` from the latest scan and the receipt: it plans with `DeletionPlan::build` (protected paths, running apps), checks running applications again right before acting, loads the cookies to keep, and runs the engine's `Flusher` on a scoped thread while forwarding its events as steps. `State` keeps a `FlushRecord` (one line per option, freed and planned bytes, skips and failures), and `view::build` turns it into `ViewState::Flushing`, `Done` or `Error` plus a `FlushView` the UI draws.

- `start_flush(dry_run, confirmed)` starts the job on a `flush` thread; every step arrives as `ViewChanged`. A real flush with an `IRREVERSIBLE` option is refused unless `confirmed`; the UI confirms by a 1.5 s hold (or typing `flush` when Settings say so). Dry runs never change anything.
- `cancel_flush` stops at the next item and keeps the work done; `retry_flush` plans only the skipped or failed options again; `dismiss_flush` closes a finished receipt. Changing the selection or scanning again also closes it.
- A finished real flush rescans automatically so the receipt shows what is left.

Every flush and dry run is written to the log file (see *Log file*).

The demo API simulates the same lifecycle with timers (and never deletes), so `HoldButton`, the receipt printing and the error/retry flow are tested in the browser (`?demo=error`, `?demo=type`).

### Settings

The Settings screen is a second screen of the same window (`ViewStore.screen`: `clean` or `settings`, opened with `Ctrl ,` or the top-bar button, left with `Esc` or *Back*). `flushr-app/src/settings_view.rs` builds a `SettingsView` (general, cleaning, cookies to keep, custom locations, updates, advanced) from `flushr-settings` and the keep list; every change applies at once and is saved.

- `set_setting(key, value)` goes through `Settings::set`, so the UI never learns about the file format. Only changes to `cleaning.custom_locations` or `updates.community_cleaners` rebuild the rules and catalog and start a rescan; they are refused while a scan or flush runs.
- `add_site` / `remove_site` edit the one list of kept domains (`flushr-core::cookies::KeepList`); a domain covers its subdomains and an invalid one is refused with a message. `list_cookie_hosts` reads each browser's cookie database read-only on a worker thread to feed the picker.
- `add_location` / `remove_location` edit the custom locations. A path the engine always refuses is kept in the list with the note *Protected*. `pick_location` opens the native folder or file dialog from Rust (`tauri-plugin-dialog`), so the webview needs no extra capability.

The demo API keeps the same rules in memory (sample sites, a protected `C:\Windows` check, a picker that returns fixed paths), so Vitest and Playwright cover opening, changing, adding and removing without a backend.

### Log file

The desktop app logs to stdout and to a daily file in the local data folder, so a flush can be audited afterwards. Nothing is sent anywhere (no telemetry).

- **Where:** `%LOCALAPPDATA%\jtorregrosa\flushr\data\logs\flushr.YYYY-MM-DD.log` (`<FLUSHR_DATA_DIR>\logs` when that variable is set). Settings → *Advanced* → *Debug log* shows the folder. The release build runs elevated but under the signed-in user's profile, so the folder is the same.
- **Retention:** one file per day; the newest 7 are kept, older ones are deleted when a file is opened or a new day starts.
- **Level:** `info`; with *Debug log* on, also `debug` for flushr's crates (`flushr_*` targets). The switch applies at once. `RUST_LOG`, when set, decides instead.
- **What a flush writes at `info`:** `flush started` (mode, options, planned bytes and items), one `planned` line per option, `source left out` (application running, with the reason), one `option done` line per option (freed bytes, removed items, skipped and failed items counted by reason) and `flush finished` (totals, refused protected items, cancelled, duration). Paths appear only at `debug` (`skipped`, `failed`, `refused`, one line per item). File contents are never logged.

`crates/flushr-app/src/logging.rs` owns the subscriber; `flush.rs` writes the flush lines from the plan and the engine's `FlushReport`, so the numbers match the receipt.

### Command palette

`Ctrl K` (or a click on the top-bar field) opens `CommandPalette` over a scrim, on either screen. It is UI only: `ui/src/lib/palette.ts` turns the current `CleanView` into results (`fuzzy` is a case-insensitive subsequence match with a small score; `entries` lists sources and options, then actions, hiding actions that cannot run now) and each result calls a `ViewStore` method (`reveal`, `rescan`, `flush`, `openSettings`, `cycleTheme`). A risky receipt is never flushed from the palette; the confirmation stays in the receipt. The dialog is a combobox over a listbox, keeps focus in the input and gives it back on close.

## Safety model

- Deletion is never implicit: scanning is read-only, and deleting requires an explicit action that builds a plan.
- Paths come only from rules plus well-known folders. Neither the scanner nor the flusher follows symlinks or junctions: a planned link is removed itself, and an item reached through a link that appeared after the scan is skipped.
- `ProtectedPaths` (system and profile roots, user libraries, sync folders, credential folders, anything inside `.git`/`.hg`/`.svn`/`.bzr`) is checked when the plan is built and again right before each item is touched; protected items are refused, never deleted. Registry keys with fewer than three components are refused.
- Every item is re-checked before acting: gone or changed items are skipped, folders are removed only when empty, files in use are skipped. Deletion is permanent (no Recycle Bin).
- Sources whose application is running are skipped with a notice; processes are never killed.
- Real flushes are tested only inside Windows Sandbox (`scripts/sandbox/`).
- Risky options (signs out, irreversible) start off and need hold-to-confirm, never a modal.
- Cookies-to-keep fails safe: if the list can't be read, cookies are not cleaned.

## Decisions

Recorded in [docs/adr/](adr/).
