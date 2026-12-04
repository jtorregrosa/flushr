# Proposal

## Why

The rules are loaded (`cleaner-rules`), but nothing turns them into concrete files yet. Every later piece — live totals in the Clean view, the receipt, the deletion plan — needs a read-only engine that resolves each option's actions to real paths on this machine and measures them, fast enough to run automatically at startup.

## What Changes

- New `flushr-scan` implementation:
  - **Environment** resolution: Windows environment variables (case-insensitive), the multi-value built-ins `$$ProgramFiles$$` / `$$CommonProgramFiles$$` (native and x86) and `%WindowsSystem%` (System32 and SysWOW64), `%LocalAppDataLow%`, `%CommonAppData%` and `%Documents%`.
  - **Variables**: cleaner `<var>` values (literal, glob, registry) expanded to the cartesian product of their values, like BleachBit.
  - **Searches**: `file`, `glob`, `walk.files`, `walk.all`, `walk.top` and `deep` (deep only over roots the caller passes; none by default).
  - **Filters**: `regex`/`nregex` on the file name, `wholeregex`/`nwholeregex` on the full path, `type` f/d.
  - **Registry**: `winreg` actions report the keys/values that exist (read-only).
  - **Safety**: never follows symlinks or junctions; an unresolved environment variable or a non-absolute expanded path skips the action and is reported, it is never walked literally.
  - **Parallel and cancellable**: options are scanned in parallel with `rayon`; a `CancelToken` stops work promptly; progress streams per option over `crossbeam-channel`.
  - **Output**: a `ScanReport` with, per option, the ordered list of items (directories after their contents) and file count / reclaimable bytes, plus non-fatal scan issues.
- `flushr scan [--json] [--cleaner <id>]… [--timings]` CLI command.
- Workspace dependencies: drop `jwalk` (deprecated by its author) and `globset` (unused); add `glob` and `winreg` (walking uses `std::fs` + `rayon`).

Out of scope (later changes): running-application detection and in-use files (`flush-engine`, which also skips sources whose app is running), the `DeletionPlan` and protected-path denylist (`flush-engine`), source grouping and risk (`source-catalog`), winapp2 rules (`winapp2-rules`).

## Capabilities

### New Capabilities
- `scan-engine`: resolving cleaner options to concrete items on this machine and measuring them, read-only, in parallel and cancellable.

### Modified Capabilities

## Impact

- Code: `crates/flushr-scan` (new modules), `crates/flushr-cli` (new `scan` subcommand), workspace `Cargo.toml`.
- Docs: `docs/architecture.md` and ADR 0001 mention `jwalk`; updated to `rayon`.
- No UI changes yet; the Tauri commands that call the scanner arrive with `clean-view`.
