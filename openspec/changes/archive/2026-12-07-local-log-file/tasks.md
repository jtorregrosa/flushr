# Tasks

## 1. Log file and level

- [x] 1.1 Add `tracing-appender` 0.2 to `[workspace.dependencies]` and `flushr-app`; `cargo deny check` passes.
- [x] 1.2 `crates/flushr-app/src/logging.rs`: subscriber with a reloadable `EnvFilter` (`info` / `info,flushr=debug`, `RUST_LOG` wins), stdout layer and daily rolling file layer (`flushr.YYYY-MM-DD.log`, 7 files) in `<data>\logs`; no file when the folder cannot be created; `set_debug(bool)` no-op without a subscriber. Unit test: the appender writes a `flushr.*.log` file into a temp folder and prunes beyond 7.
- [x] 1.3 `lib.rs`: initialize logging from `Paths::from_system()` first and apply the saved `advanced.debug_log` right after the settings load; `State::set_setting` re-applies the level. Test: `set_setting("advanced.debug_log", "true")` succeeds without a subscriber.

## 2. Flush records

- [x] 2.1 `flush.rs`: log the start, each planned option and blocked source, each option result (freed, removed, skip and fail counts by reason), and end totals at `info`; each skipped, failed and refused item with its target at `debug`. Unit tests for the summary formatting (counts grouped by reason, no path in the `info` text).

## 3. Settings and docs

- [x] 3.1 `AdvancedView.log_dir` filled from the data folder; regenerate `ui/src/lib/bindings.ts` (`cargo test -p flushr-app export_bindings`); settings_view test asserts the folder.
- [x] 3.2 UI: *Debug log* row description names the folder and says file paths are included; demo API returns a folder; `pnpm check` and `pnpm test` pass.
- [x] 3.3 Docs: `docs/architecture.md` names the log folder, levels and retention; DESIGN.md settings table notes the row text.
- [x] 3.4 `pwsh scripts/ci.ps1` green (every gate except *UI e2e*, which cannot launch on this machine: no Playwright browser is installed; the *Debug log* row was checked in the demo UI instead).

## Workflow follow-up

- PR from `change/local-log-file`, squash merge, archive the change.
