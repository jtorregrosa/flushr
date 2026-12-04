## 1. Model and storage

- [x] 1.1 Add `serde` and `toml` to `flushr-settings`; settings model with defaults, lower-case enums and `#[serde(default)]` (D1), unit tests for defaults and partial files
- [x] 1.2 `Loaded`/`Recovery`, `load_settings[_from]`, `save_settings[_to]` with version check and timestamped backups (D2); tests for missing, corrupt, wrong type, bad choice, newer version, round trip
- [x] 1.3 `Settings::set` by dotted key, `keys()` listing, custom location validation and normalization (D3, D4); `update_settings[_in]`; tests for valid, unknown key, invalid value, relative path, duplicates
- [x] 1.4 `selections.json` load/save with recovery; tests

## 2. Command line

- [x] 2.1 `flushr settings [--json]`, `settings set <key> <value>`, `settings reset`; recovery notice on stderr; unit and integration tests with `FLUSHR_CONFIG_DIR`
- [x] 2.2 `scan` and `flush` format sizes with the configured units
- [x] 2.3 Docs: crate docs, README, `docs/architecture.md`; note custom-location scanning and Expert mode on issue #21

## 3. Verify

- [x] 3.1 `pwsh scripts/ci.ps1` passes
- [x] 3.2 PR describes the file layout and the recovery behaviour
