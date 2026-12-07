# Design

## Context

`flushr_app::run` installs `tracing_subscriber::fmt()` on stdout with an `EnvFilter` (`RUST_LOG`, else `info`). Release builds use `windows_subsystem = "windows"`, so stdout goes nowhere. `Paths::from_system()` already resolves the local data folder through `flushr_settings::data_dir()` (`FLUSHR_DATA_DIR`, else `ProjectDirs("io.github", "jtorregrosa", "flushr").data_local_dir()`, i.e. `%LOCALAPPDATA%\jtorregrosa\flushr\data`). `advanced.debug_log` is stored and drawn but read by nothing. The flush runs in `flush::run` (Tauri-free), which sees the plan, the steps and the final `FlushReport`.

## Goals / Non-Goals

**Goals:**
- One place (`crates/flushr-app/src/logging.rs`) that owns the subscriber, the file and the level.
- Flush records written from `flush.rs`, where the plan and report are at hand, and testable without Tauri.

**Non-Goals:**
- A log viewer in the UI. DESIGN.md §7 lists BleachBit's "plain-text log" (its log pane) under *Don't inherit*; a file on disk for audits is not that pane.
- Logging for the CLI (`flushr-cli` prints its own report).
- Size-based rotation.

## Decisions

### `tracing-appender` rolling file, written synchronously
`tracing_appender::rolling::RollingFileAppender::builder()` with `Rotation::DAILY`, prefix `flushr`, suffix `log` and `max_log_files(7)`, passed to a `fmt` layer as its `MakeWriter` directly, without `non_blocking`. The non-blocking writer needs a `WorkerGuard` kept alive until exit, but Tauri's `run` ends the process without returning, so the last lines (the end of a flush right before *Close after flushing*) could be lost. Log volume is small (a few lines per option at `info`), so blocking writes cost nothing measurable. Alternative: hand-rolled file writer; rejected, the appender already handles dated names and pruning, and it is a tokio-rs crate under MIT like `tracing`.

### One reloadable filter in front of two layers
`registry().with(reload::Layer<EnvFilter>).with(fmt stdout).with(fmt file, no ANSI)`. The filter is `info` or `info,flushr=debug` (an `EnvFilter` target directive matches by prefix, so `flushr` covers `flushr_app`, `flushr_clean`, `flushr_scan`, …; dependencies such as `wry` stay at `info`). The reload handle lives in a `OnceLock`; `logging::set_debug(bool)` swaps the filter. `State::set_setting` calls it after saving, so the toggle applies at once and no restart note is needed; with no subscriber installed (tests) it does nothing. When `RUST_LOG` is set the handle is not stored and the setting is ignored, so developers keep control.

The logger starts at `info` before anything else; the setup hook switches it to `debug` right after `State::load` reads `settings.toml`, before the window shows. Reading the settings a second time earlier was rejected: loading moves a damaged file aside, and a second load would hide that recovery from the state that reports it. Only the version and log-folder lines precede the switch, and they are `info`.

### Paths only at debug, never contents
`info` lines carry option ids, byte and item counts and reason texts. Skip and fail reasons are grouped by text with a count (`2 in use, 1 gone`) so one line per option stays short whatever the item count. Each skipped, failed or refused item is a separate `debug` line with its target (`Target` path, registry key and value name, or native command). The engine never hands the app file contents, and no line formats item data.

### Log folder shown in Settings, no *Open folder* action
`AdvancedView` gains `log_dir: Option<String>` (`<data>\logs`), and the *Debug log* row description names it. An *Open logs folder* button would need a new component state in Figma, a shell-open permission (the opener plugin or spawning `explorer.exe` from an elevated process), and it adds a second action to a page that holds only toggles and lists (DESIGN.md §1, one primary action, instrument not toy). The path in the row is selectable text the owner can paste into Explorer; docs name it too.

### Where flush lines are written
`flush::run` logs the start and the plan (after `DeletionPlan::build`) and, once the engine returns, each `OptionResult`, each `Blocked` source and the totals from the `FlushReport`. Logging from the report, not from progress events, keeps every number equal to what the receipt shows. Formatting lives in small pure functions (`option_summary`, `reason counts`) with unit tests.

## Risks / Trade-offs

- [A debug flush of many files writes one line per skipped or failed item] → only skipped, failed and refused items are logged per item, never every deleted file; a day's file is pruned after 7 files.
- [Elevated release builds write the log as administrator] → the folder is the same per-user data folder the app already uses; files stay readable by the user.
- [`max_log_files` prunes only when a file is opened or rolled] → acceptable: pruning on start and at each new day bounds the folder.

## Migration Plan

None: the folder is created on first start. Rollback removes the module; old log files stay until the user deletes them.
