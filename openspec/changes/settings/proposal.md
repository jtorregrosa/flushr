## Why

DESIGN.md §6 lists the Settings page: theme, size units, language, window geometry, show only installed apps, close after flushing, how risky flushes are confirmed, expert mode, custom locations, updates, beta releases, community cleaners and the debug log. The app also has to remember which options the user switched on per source, so the derived row toggle (source-catalog) can restore the last selection. None of this is stored today: `flushr-settings` only holds the cookies to keep list. Every later view change (Clean view, Settings view, first run) needs one typed, versioned settings model that never crashes the app when the file is damaged.

## What Changes

- `flushr-settings` gains a typed `Settings` model saved as `settings.toml` in the config folder, with a `version` field (1). Every field has a default, so a partial file fills the gaps; unknown keys are ignored.
- Loading never fails the app: a file that cannot be parsed, has wrong value types or a newer `version` is moved aside to a timestamped backup and defaults are used; the caller is told what happened so the UI can show a notice. A missing file is the defaults, silently.
- Changes apply at once: a single-key update API (`cleaning.expert = true`) validates the value, updates the model and saves atomically. Invalid values are rejected and nothing changes.
- Custom locations are validated on input: absolute Windows paths only (drive or UNC), duplicates ignored case-insensitively.
- Per-source selections (`SourceSelection` from the catalog) are saved in `selections.json`, with the same backup-and-default recovery.
- CLI: `flushr settings [--json]`, `flushr settings set <key> <value>`, `flushr settings reset`. `scan` and `flush` print sizes in the configured units.

Out of scope: the Settings view and the other consumers in the app (theme, window geometry, close after flushing, hold-to-confirm), which land with the view changes; scanning custom locations as the *Custom* System option and Expert-mode relaxations, which join the native System options change (#21); downloading winapp2.ini behind *Community cleaners* (#23). The cookies to keep list stays in its own JSON file because an unreadable list must fail safe, not fall back to defaults.

## Capabilities

### New Capabilities
- `settings`: the settings model, its storage and recovery, single-key updates, saved selections and the `flushr settings` commands.

### Modified Capabilities
None.

## Impact

- Crates: `flushr-settings` (new `settings` and `selections` modules; new deps `serde`, `toml`), `flushr-cli` (`settings` subcommand; `scan`/`flush` read the units setting).
- New files in the config folder: `settings.toml`, `selections.json`, and `*.bak` backups after recovery.
- No new third-party crates; `toml` and `serde` are already workspace dependencies.
