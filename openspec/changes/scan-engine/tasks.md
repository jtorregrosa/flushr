## 1. Dependencies and docs

- [x] 1.1 Workspace `Cargo.toml`: remove `jwalk` and `globset`; add `glob`, `winreg`; `flushr-scan` depends on core, rayon, glob, crossbeam-channel, directories, serde, thiserror, winreg (Windows target); dev-deps tempfile, flushr-cleanerml
- [x] 1.2 Update `docs/architecture.md` and ADR 0001 (`rayon`, scan has no `DeletionPlan`)

## 2. Environment and expansion

- [x] 2.1 `env.rs`: `Environment::from_process()` / `from_pairs()`, case-insensitive lookup, `%WindowsSystem%`, `%LocalAppDataLow%`, `%CommonAppData%`, `%Documents%`, `$$ProgramFiles$$`, `$$CommonProgramFiles$$`; unit tests
- [x] 2.2 `registry.rs`: `Registry` port, hive parsing, `WinRegistry` (read-only), in-memory fake for tests
- [x] 2.3 `expand.rs`: cartesian expansion of cleaner variables (literal, glob, winreg) and multi-value env, glob escaping of substituted text, slash normalization, absolute check, `UndefinedEnv`/`NotAbsolute` errors; unit tests incl. the profile scenario

## 3. Searches and measurement

- [x] 3.1 `search.rs`: `file`, `glob`, `walk.files`, `walk.all`, `walk.top`, `deep` (caller roots) with a link-safe parallel walk; unreadable entries → issues
- [x] 3.2 `filter.rs`: regex/nregex on name, wholeregex/nwholeregex on full path, type f/d
- [x] 3.3 `winreg` actions → registry items; unsupported hive → issue
- [x] 3.4 Per-option result: dedup case-insensitive, `files`, reclaimable `bytes` (Delete files only), `Unsupported` status

## 4. Scanner

- [x] 4.1 `ScanRequest`/`Selection`, `ScanReport`, `ScanEvent`, `CancelToken`; `Scanner::scan` with `rayon` across options, rule order preserved, events emitted, cancellation checks
- [x] 4.2 Integration tests (tempfile trees + inline CleanerML): one per spec scenario incl. junction, access denied, cancellation < 200 ms, read-only check, event order, selection
- [x] 4.3 Ignored benchmark test (50,000 files) with timing output

## 5. CLI

- [x] 5.1 `flushr scan [--json] [--cleaner <id>]... [--timings]` + integration test (JSON shape, exit code, unknown cleaner → 2)
- [x] 5.2 Mention `flushr scan` in README and crate docs

## 6. Verify

- [x] 6.1 `pwsh scripts/ci.ps1` green
- [x] 6.2 Release `flushr scan --timings` on this machine recorded in the PR (< 2 s warm)
