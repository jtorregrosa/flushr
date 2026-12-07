# Proposal

## Why

The owner ran the first real flush on their own machine and wanted to read what it did afterwards, but there was nothing to read: the app logs only to stdout, and the release build is a GUI app with no console, so every message is lost. A permanent delete must be auditable after the fact. The *Debug log* setting exists in `settings.toml` and Settings but changes nothing.

## What Changes

- The desktop app writes its log to a rolling file in its local data folder (`<data>\logs\flushr.YYYY-MM-DD.log`, by default `%LOCALAPPDATA%\jtorregrosa\flushr\data\logs`), one file per day, keeping the last 7. Stdout logging stays for development. No telemetry: the file never leaves the machine.
- Level `info` by default; `debug` for flushr's own crates while `advanced.debug_log` is on. Turning the setting on or off applies at once, without a restart. `RUST_LOG`, when set, still wins.
- A flush logs its essentials at `info`: start (mode, options, planned bytes and items), each planned option and each source skipped because its application runs, each option's result (freed, removed, items skipped grouped by reason, items that failed grouped by error, protected items refused) and the end totals (freed, removed, skipped, failed, refused, cancelled, duration). File contents are never logged; item paths appear only at `debug`.
- Settings: the *Debug log* row says where the log is kept and that file paths are included while it is on. No *Open folder* action (see design.md).
- Docs name the log folder.

## Capabilities

### New Capabilities
- `app-logging`: where the desktop app keeps its log, how long, at which level, and what a flush records in it.

### Modified Capabilities
- `settings-view`: the *Debug log* row names the log folder and applies without a restart.

## Impact

- `crates/flushr-app`: new `logging` module (subscriber with a reloadable filter, stdout and file layers); `lib.rs` initializes it with the data folder and the saved setting; `flush.rs` logs the flush; `commands::set_setting` re-applies the level; `settings_view.rs` adds the log folder to `AdvancedView` (regenerated `bindings.ts`).
- `ui/`: *Debug log* row description; demo API returns a log folder.
- New dependency `tracing-appender` 0.2 (MIT, tokio-rs), added to `[workspace.dependencies]`; `tracing-subscriber` gains the `registry` use (already a dependency).
- Docs: `docs/architecture.md` (or a short logging note) names the log folder.
