# Tasks

## 1. Rule model

- [x] 1.1 `flushr-core`: `ActionKind::Json`, `Ini`, `OfficeRegistryModifications`, `NativeCommand::ShellChangeNotify`, attribute-aware `from_command`, shorter `UNSUPPORTED_COMMANDS`; unit tests
- [x] 1.2 `flushr-cleanerml`: converter passes `address`/`section`/`parameter`, reports missing ones; tests for the spec scenarios; snapshot updated

## 2. Scan

- [x] 2.1 `flushr-scan`: `Operation::Edit(Edit)` for JSON/INI/XCU items (serde `kind: edit`), plan identity includes parameters; `SystemNative` probes `ShellChangeNotify`; tests

## 3. Flush

- [x] 3.1 `flushr-clean`: `app_data` module with atomic `replace`, `SkipReason::Unrecognized`, dispatch from `run_path` for edit and row-cleaner items (dry run checks format only)
- [x] 3.2 JSON edit (`serde_json` `preserve_order`) with unit tests
- [x] 3.3 INI edit with unit tests
- [x] 3.4 XCU edit (`quick-xml`) with unit tests
- [x] 3.5 SQLite row cleaners (Chromium history/favicons/autofill/keywords/databases, Firefox history/favicons) with fixture tests
- [x] 3.6 `SHChangeNotify` in `os::native::SystemNative`
- [x] 3.7 Integration tests through scan → plan → flush for each spec scenario

## 4. Catalog, CLI, docs

- [x] 4.1 Update catalog/CLI tests that used `google_chrome/cache` as the unsupported example; check `flushr catalog` has no issues
- [x] 4.2 Sandbox: fake Chrome profile edited by a real flush; run `scripts/sandbox/run.ps1`
- [x] 4.3 Docs: README/architecture (flushr-clean row), DESIGN.md if defaults wording changes

## 5. Verify

- [x] 5.1 `pwsh scripts/ci.ps1` green
- [x] 5.2 PR with sandbox result
