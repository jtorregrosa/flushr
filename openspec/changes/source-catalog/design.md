# Design

## Context

`cleaner-rules` loads 64 Windows cleaners from the vendored BleachBit corpus and `scan-engine` measures their options. The Clean view (DESIGN.md §5) works with **sources**: one row per app, grouped by category, a risk tag per option, a derived row toggle and safe defaults. BleachBit keeps that knowledge in three places: the CleanerML `<warning>` text, its hard-coded `System` cleaner (`Cleaner.py`), and `auto_hide` (hide a cleaner when nothing was found). flushr has none of them yet.

## Goals / Non-Goals

**Goals:**
- A reviewable, curated table of categories and risks, checked for completeness against the shipped rules by tests.
- Pure, I/O-free catalog and selection logic in `flushr-core`, ready for the `clean-view` and `settings` changes.
- A *System* source with the Windows clutter BleachBit cleans, expressed as CleanerML so it goes through the same parser, scanner and (later) flush engine.

**Non-Goals:**
- Persisting selection and settings (`settings`).
- Native System options: Recycle Bin, DNS cache, clipboard, Windows Update leftovers (follow-up issue; they need OS APIs, not file rules).
- UI rows, item counts in the receipt (`clean-view`).

## Decisions

### D1. flushr-authored CleanerML in `crates/flushr-cleanerml/rules/`
`build.rs` embeds `cleaners/*.xml` (vendored, replaced wholesale by `scripts/sync-cleaners.ps1`) and `rules/*.xml` (flushr-authored) into one sorted `FILES` table; a duplicate file name across the two folders fails the build. `system.xml` has options:
- `tmp` — `walk.all` of `%Temp%` with `nwholeregex` keeping the `Low` folder itself (its contents are cleaned), like BleachBit.
- `windows_tmp` — `walk.all` of `%WinDir%\Temp` (administrator).
- `logs` — Windows Error Reporting queues/archives (user and machine) and the modern Windows log globs from BleachBit's list; obsolete XP paths (Dr Watson, `pchealth`) are left out (administrator).
- `memory_dump` — `%WinDir%\memory.dmp`, `%WinDir%\Minidump\*.dmp` (administrator).
- `prefetch` — `%WinDir%\Prefetch\*.pf` (administrator, `SLOW`: the first launches after cleaning are slower).
- `muicache` — `winreg` deletion of the two MUICache keys under `HKCU`.
BleachBit's single `tmp` is split so the user temp folder can be on by default while the Windows one, which needs elevation, is not.
*Alternative:* hard-code System in Rust like BleachBit — rejected, it would bypass the rule model and the scanner.

### D2. Curated data as embedded TOML
`crates/flushr-core/src/catalog/catalog.toml`, `include_str!`'d and parsed with `toml` + `serde` (`deny_unknown_fields`). One table per cleaner:
```toml
[google_chrome]
category = "browsers"
options.cookies = { risk = "SIGNS OUT", level = "caution" }
options.passwords = { risk = "IRREVERSIBLE", level = "danger" }

[windows_defender]
category = "system"
admin = true            # applies to every option
```
Fields: `category` (required), `admin`/`expert` at cleaner level, and per option `risk` + `level` (both or neither), `admin`. Entries are explicit per cleaner (no wildcard by option id), so each tag is a reviewed decision. A parse failure of the embedded file is a bug caught by a unit test; the API still returns `Result`.
*Alternative:* a Rust `match` table — compile-checked but harder to review and to diff against the corpus.

### D3. Risk vocabulary
Tags: `SIGNS OUT` (cookies, site data, sync tokens), `LOSES TABS` (session restore — new, added to DESIGN.md), `LOSES DOWNLOADS` (offline packages that must be fetched again: Gradle, `node_modules`, virtualenvs, podcasts), `SLOW` (rebuild or long run: vacuum, prefetch, thumbnails, mail index, deep scan), `IRREVERSIBLE` (data the user created: passwords, form data, chat logs, recordings, backups, AI memory). Level `danger` for passwords, chat logs, recordings, backups and quarantine; `caution` otherwise. Plain history, cache, logs, MRU and crash reports carry no tag (DESIGN.md: "history isn't a risk").

### D4. Model (`flushr_core::catalog`)
- `Category { System, Browsers, Apps, Dev, Media, Other }` (ordered as listed), `RiskTag`, `RiskLevel`, `Risk { tag, level }`.
- `SourceOption { id, label, warning, risk: Option<Risk>, admin, expert, supported, default_on }`; `supported` = `CleanerOption::unsupported_commands()` is empty.
- `Source { id, label, category, expert, options }`; `Catalog { sources }` sorted by category then lower-cased label; `source(id)`.
- `CatalogData::embedded() -> Result<CatalogData, CatalogDataError>`; `Catalog::build(&RuleSet, &CatalogData) -> (Catalog, Vec<CatalogIssue>)` with `CatalogIssue { MissingCategory{cleaner}, MissingRisk{cleaner, option}, UnknownCleaner{cleaner}, UnknownOption{cleaner, option} }`. A warning-bearing option without risk entry gets no tag and an issue; never guessed.
- `default_on = risk.is_none() && supported && !admin && !expert`.

### D5. Selection (`SourceSelection`)
`SourceSelection { selected: BTreeSet<OptionId>, remembered: Option<BTreeSet<OptionId>> }`, `Serialize`/`Deserialize` for `settings`. Methods on `Source`: `default_selection()`, `is_on(&sel)`, `set_row(&mut sel, on)`, `set_option(&mut sel, id, on)`, `detail(&sel) -> String` (`N of M on`). Row on: remembered options that still exist and are supported → else defaults → else every supported option (a source whose options are all risky can still be turned on deliberately). Row off: remember current set, clear. Unsupported options are ignored by `set_option`. The selection is created with the defaults — sources start on when they have any default option.

### D6. Presence
`Catalog::visible(&self, present: impl Fn(&CleanerId) -> bool, only_installed: bool, expert: bool) -> Vec<&Source>`; `system` is always present. `flushr-scan` adds `ScanReport::present_cleaners() -> BTreeSet<CleanerId>` (any option with at least one item). This needs the scan to cover all options, which it already does at startup.

### D7. CLI `flushr catalog [--json]`
Text: category heading, `  id  Label`, `    option  Label  [default on] [TAG level] [admin] [expert] [unsupported]`; issues after a blank line; exit 1 when issues exist. JSON: `{ sources: [{ id, label, category, expert, options: [{ id, label, risk, level, admin, expert, supported, defaultOn }] }], issues: [string] }`.

### D8. Tests
Unit tests for TOML parsing, build/defaults/issues with inline rule sets, selection transitions (spec scenarios), visibility. Shipped-data tests (completeness = empty issue list, Chrome and `system` scenarios) live in `crates/flushr-cli/tests/catalog.rs`, the first crate that depends on both the rules and the catalog, avoiding a dev-dependency cycle between `flushr-core` and `flushr-cleanerml`. The cleaner snapshot is updated for `system`.

## Risks / Trade-offs

- [Curated tags drift from the corpus on sync] → completeness tests fail on any new warning-bearing option, new cleaner or removed option.
- [My risk judgments may differ from the owner's] → the table is one reviewable TOML file; the PR lists the dangerous and caution entries.
- [`muicache` deletes registry keys the shell rebuilds] → no tag; it is what BleachBit does, and the flush engine (not this change) performs the deletion.
- [Administrator options listed but off] → they become reachable through *Restart as administrator* (ADR 0008).
