## 1. Dependencies and docs

- [x] 1.1 Workspace `Cargo.toml`: add `sysinfo` and `windows-sys`, remove unused `trash`; `flushr-clean` depends on core, scan, rayon, crossbeam-channel, directories, rusqlite, serde, thiserror, sysinfo, winreg and windows-sys (Windows target); dev-deps tempfile, flushr-cleanerml
- [x] 1.2 Update `docs/architecture.md` (flushr-clean row, safety model) and README (`flushr flush`)

## 2. Safety building blocks

- [x] 2.1 `protect.rs`: `ProtectedPaths`, `Depth`, `UserFolders`, `for_windows`, version-control rule, registry depth rule; unit tests per depth and per scenario
- [x] 2.2 `running.rs`: `ProcessList::from_system()/from_entries()`, `RunningApps::detect`; unit tests (exe, same user, lock path)
- [x] 2.3 `registry.rs`: `RegistryEditor`, `WinRegistryEditor`, `MemoryRegistryEditor`; unit tests
- [x] 2.4 `sqlite.rs`: header check, vacuum, busy mapping; unit tests with a real database and a text file

## 3. Plan and execution

- [x] 3.1 `plan.rs` + `report.rs` types; `DeletionPlan::build` (selection, unsupported, blocked, dedup, refused, totals); unit tests
- [x] 3.2 `execute.rs`: `Flusher` with re-validation, file/link/folder/registry/vacuum actions, error mapping, dry run, events, cancellation, parallel options
- [x] 3.3 Integration tests in `crates/flushr-clean/tests/` for every spec scenario that touches the file system (junctions, read-only, held-open file, non-empty folder, dry run, cancellation)

## 4. Elevation

- [x] 4.1 `os/elevation.rs` (`#[allow(unsafe_code)]`, Windows only): `is_elevated`, `restart_elevated`, `ELEVATED_RESTART_FLAG`; safety comments on every `unsafe` block; smoke test

## 5. Command line and sandbox

- [x] 5.1 `flushr flush [--dry-run | --yes] [--cleaner]... [--option]... [--json]` + integration tests (missing flag exits 2; dry run JSON; unknown option exits 2)
- [x] 5.2 `scripts/sandbox/run.ps1` + `inside.ps1`; update `scripts/sandbox/README.md`; run it once and record the summary in the PR
- [x] 5.3 Follow-up issues: `app-data-cleaners` (remaining modify commands), hand-over and *Restart as administrator* note on #9

## 6. Verification

- [x] 6.1 `pwsh scripts/ci.ps1` passes
- [x] 6.2 PR description lists the protected locations and the sandbox result
