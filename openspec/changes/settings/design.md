## Context

`flushr-settings` already owns the config folder (`config_dir()`, `FLUSHR_CONFIG_DIR` override) and the cookies to keep list (`cookies-to-keep.json`, fail-safe). The catalog defines `SourceSelection` (serde) for the derived row toggle. ADR 0003 keeps I/O out of `flushr-core`, so persistence lives here. The view changes (#9–#13) will read and write these settings through Tauri commands; this change only builds the model, storage and CLI.

## Goals / Non-Goals

**Goals:** one typed model with defaults, versioned TOML, recovery that never crashes, single-key updates that save at once, saved selections, CLI access.

**Non-Goals:** UI, applying theme/window/close-after-flush, scanning custom locations, Expert-mode relaxations, winapp2 download, migrations between versions (there is only version 1).

## Decisions

### D1 Model

```rust
pub struct Settings { pub general: General, pub cleaning: Cleaning, pub updates: Updates, pub advanced: Advanced }
pub struct General { pub theme: Theme, pub units: Units, pub language: Language, pub remember_window: bool }
pub struct Cleaning { pub only_installed: bool, pub close_after_flush: bool, pub confirm: Confirm, pub expert: bool, pub custom_locations: Vec<String> }
pub struct Updates { pub check: bool, pub beta: bool, pub community_cleaners: bool }
pub struct Advanced { pub debug_log: bool }
```

Enums serialize lower case (`Theme{System,Paper,Ink}`, `Language{Auto,En}`, `Confirm{Hold,Type}`); `Units` is `flushr_core::size::Units` (already serde, lower case). Every struct uses `#[serde(default)]` so missing keys take defaults; unknown keys are ignored (no `deny_unknown_fields`) so a newer app's extra keys do not break an older one within the same version. Serialized form: `version = 1` then `[general]`, `[cleaning]`, `[updates]`, `[advanced]` (a private `File { version, #[serde(flatten)] settings }` wrapper). Field names are `snake_case` and are the dotted keys.

Alternative: one JSON file for everything. Rejected: TOML is what the issue and ADR ask for and is easier to read and edit by hand.

### D2 Recovery

`load_settings_from(dir) -> Loaded<Settings>` where `Loaded<T> { value: T, recovered: Option<Recovery> }` and `Recovery { backup: Option<PathBuf>, reason: String }`. Missing file → defaults, no recovery. Read error other than not-found → defaults + recovery without backup (the file may be fine; do not move it). Parse/type/choice error or `version > 1` or `version < 1` → rename to `settings.toml.<unix seconds>.bak` (suffix `-1`, `-2` if it exists), defaults, recovery with the reason. Backups are never deleted by flushr. Saving after recovery writes a fresh file.

`selections.json` uses the same `Loaded` shape: `BTreeMap<CleanerId, SourceSelection>`; damaged → backup + empty.

The cookies to keep list does **not** use this path: an unreadable keep list must stop cookie cleaning, not reset it.

### D3 Single-key updates

`Settings::set(&mut self, key: &str, value: &str) -> Result<(), SetError>`: serialize to a `toml::Table`, find the section and field (unknown → `SetError::UnknownKey` listing valid keys), parse `value` as a TOML value (`toml::from_str` of `v = <value>`; if that fails, treat the raw text as a string so `si` and `hold` work unquoted), replace, deserialize the table back into `Settings` (type/choice errors → `SetError::InvalidValue` with the serde message), then run `validate()` (custom locations). Only on success is `self` replaced. `settings_keys()` lists dotted keys and values for display (`flatten()` → `Vec<(String, toml::Value)>`).

`update_settings(dir, key, value) -> Result<Settings, SettingsError>` = load (recovering if needed) + set + save, so every change hits disk at once.

### D4 Custom locations

Normalization: `/` → `\`, collapse repeated separators except the UNC prefix, strip a trailing `\` except after `X:`. Absolute = `X:\…` (ASCII letter) or `\\server\share`. Dedupe keeps the first spelling, compared lowercase. Rejection reasons name the offending path. Protected-path checks happen when the locations are scanned (#21), because Expert mode changes them.

### D5 CLI

`flushr settings` text: `key = value` per line (TOML rendering of the value); `--json`: object keyed by dotted key. `set` prints the new `key = value`; errors → stderr, exit 2. `reset` saves defaults (keeping no backup — the user asked for it). Every subcommand prints `settings.toml was damaged (<reason>); kept a backup at <path> and used the defaults` on stderr when recovery happened. `scan` and `flush` load settings (recovery reported the same way) and format sizes with `settings.general.units`.

## Risks / Trade-offs

- Unknown keys are dropped on the next save → acceptable within version 1; a future version bump will migrate explicitly.
- Timestamped backups can accumulate → only after damage, which is rare; the UI notice shows the path.
- Settings and selections are written from the UI on every change → files are tiny and writes atomic; no debouncing needed here.
