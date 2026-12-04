# Proposal

## Why

flushr can now load rules, scan, and tell which options are safe by default, but it cannot remove anything. The product promise is *delete exactly what the scan showed, nothing else*: a reviewable plan built from the scan, a denylist that no rule can get past, re-validation right before each deletion, the same plan for the dry run, and a per-option result that becomes the receipt.

## What Changes

- New `flushr-clean` implementation:
  - **Deletion plan**: built only from a `ScanReport` and a selection; deduplicated across options; options whose app is running are blocked; items in protected locations are refused up front. Serializable, with totals, so the UI and CLI can show it before anything happens.
  - **Protected locations**: a built-in denylist derived from BleachBit's `protected_path.xml` (Windows and cross-platform entries) with depth semantics (exact, children, any descendant) plus version-control folders (`.git`, `.hg`, `.svn`, `.bzr`) anywhere. Checked at plan time and again at execution.
  - **Execution**: re-validates every item right before acting (still exists, same kind, no link or junction on the way, still not protected); removes files (clearing read-only), links (the link, never the target), and folders only when empty; deletes registry keys and values; runs `sqlite.vacuum` on files that really are SQLite databases. Files in use are skipped, access denied is reported as a failure that needs administrator rights.
  - **Dry run**: the same plan and the same checks, with no change on disk or in the registry.
  - **Running applications**: CleanerML `<running>` detectors (process name, optionally same user; lock-file path) block a source; checked when planning and again when executing; processes are never terminated.
  - **Result**: per option freed bytes, deleted count, skipped and failed items with reasons; progress events per option; cancellable.
  - **Elevation (ADR 0008, OS layer only)**: `is_elevated()` and `restart_elevated()` (`ShellExecuteExW` with `runas` and the fixed `--elevated-restart` flag). The only `unsafe` code in the workspace, confined to `flushr_clean::os`.
- `flushr flush [--dry-run | --yes] [--cleaner <id>]... [--option <cleaner/option>]... [--json]` CLI command. Without `--yes` it never deletes.
- `scripts/sandbox/`: run a real flush inside Windows Sandbox against a synthetic profile and verify that protected and linked data survive.

Out of scope, tracked as follow-up issues: the remaining modify commands (`cookie`, `chrome.*`, `mozilla.*`, `json`, `ini`, `office_registrymodifications`, `win.shell.change.notify`) are skipped as *not available yet* until the `app-data-cleaners` change; cookies to keep (#7); native System options (#21); the single-instance hand-over and the *Restart as administrator* row (clean view, #9).

## Capabilities

### New Capabilities
- `flush-engine`: turning scan results into a reviewable deletion plan and executing it safely, with dry run, running-app checks, per-option results and elevation helpers.

### Modified Capabilities

## Impact

- Code: `crates/flushr-clean` (new modules, depends on `flushr-core`, `flushr-scan`, `rusqlite`, `sysinfo`, `winreg`, `windows`), `crates/flushr-cli` (new `flush` subcommand), workspace `Cargo.toml` (`sysinfo`, `windows`; `trash` removed because deletion is permanent).
- Scripts: `scripts/sandbox/run.ps1`, `scripts/sandbox/inside.ps1`.
- Docs: `docs/architecture.md`, README.
- Risk: this is the first code that deletes data. Tests only delete inside temporary folders they create; full flushes run only in Windows Sandbox.
