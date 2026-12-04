# Proposal

## Why

The scan engine measures cleaner options, but the Clean view does not show options: it shows **sources** (one row per app) grouped by category, each with a risk tag and a safe default selection (DESIGN.md §5). Nothing in the code knows that `google_chrome/passwords` is irreversible, that `cookies` signs the user out, which options start selected, or which sources belong under *Browsers*. BleachBit also has a hard-coded *System* cleaner (temporary files, logs, memory dumps, prefetch) that does not exist in the vendored CleanerML corpus, so flushr currently cannot clean the most common Windows clutter at all.

## What Changes

- **System source**: a flushr-authored CleanerML file `system.xml` (cleaner `system`, label *System*) embedded alongside the vendored corpus from a separate folder, so `scripts/sync-cleaners.ps1` never touches it. Options expressible in CleanerML: `tmp` (user temp folder, keeping the `Low` integrity folder), `windows_tmp` (Windows temp folder, needs administrator rights), `logs` (Windows Error Reporting queues and Windows log files), `memory_dump`, `prefetch` and `muicache`. Options that need native code (Recycle Bin, DNS cache, clipboard, Windows Update leftovers) are out of scope and tracked as a follow-up issue.
- **Curated catalog data** `catalog.toml`, embedded in `flushr-core`: a category for every cleaner (`browsers`, `system`, `apps`, `dev`, `media`, `other`), and for options with a real side effect a risk tag (`SIGNS OUT`, `LOSES TABS`, `LOSES DOWNLOADS`, `SLOW`, `IRREVERSIBLE`) with a level (`caution` or `danger`), plus flags for options that need administrator rights or Expert mode.
- **Catalog model** in `flushr-core::catalog` (pure, no I/O): builds `Source`s (cleaner id, label, category, options with risk, admin, expert and support flags, default on/off) from the loaded `RuleSet` and the curated data, ordered by category then label.
  - Safe defaults: an option starts on only when it has no risk tag, every action is supported, it needs no administrator rights and is not Expert-only.
  - Completeness checks: every shipped cleaner has a category, every option carrying a CleanerML `<warning>` has a risk entry, and every catalog entry names an existing cleaner/option. Tests fail when the vendored corpus changes without updating the catalog.
- **Selection model** (pure): per-source set of selected options with the derived row toggle — turning a row on restores the options that were on last time (the safe defaults the first time), turning it off clears every option, the row is on exactly when at least one option is on, and a detail text `N of M on`.
- **Presence**: a source is *installed* when its scan found at least one item (BleachBit `auto_hide`); `system` is always shown, Expert-only sources are hidden unless Expert mode is on.
- `flushr catalog [--json]` CLI command listing sources by category with their options, risk and default.
- DESIGN.md: add the `LOSES TABS` tag (session restore) to the risk tag table.

Out of scope: persisting the selection and settings (`settings`), the Clean view rows (`clean-view`), deleting anything (`flush-engine`), native System options (follow-up issue), winapp2 sources (`winapp2-rules`).

## Capabilities

### New Capabilities
- `source-catalog`: grouping cleaners into categorised sources with risk tags, safe defaults, derived row selection and presence.

### Modified Capabilities
- `cleaner-rules`: the shipped rule set also includes flushr-authored CleanerML files (the `system` cleaner) kept apart from the vendored corpus.

## Impact

- Code: `crates/flushr-core` (new `catalog` module and `catalog.toml`, `toml` dependency), `crates/flushr-cleanerml` (second embedded folder `rules/`, `system.xml`, snapshot), `crates/flushr-scan` (presence helper on `ScanReport`), `crates/flushr-cli` (new `catalog` subcommand).
- Docs: DESIGN.md risk tags, crate README of `flushr-cleanerml`, `docs/architecture.md` data flow.
- No UI changes yet.
