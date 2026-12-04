# Proposal: winapp2-rules

## Why

CleanerML covers 65 Windows sources. winapp2.ini, the community database CCleaner and BleachBit
read, covers about 4,000 more applications, including games, launchers and the many Chromium
browsers. ADR 0004 already decided flushr reads both formats. M1 needs the parser and the mapping
so that later changes (settings, Clean view) can switch community cleaners on.

## What Changes

- `flushr-winapp2` parses winapp2.ini text into the same `flushr-core` rule model as CleanerML.
  It reads `Detect`, `DetectFile`, `FileKey`, `RegKey`, `ExcludeKey`, `Warning`, `LangSecRef`
  and `Section`. It accepts `SpecialDetect`, `DetectOS` and `Default` with fixed meanings.
  winapp2 is untrusted downloaded data. flushr never executes anything from it. It checks the
  file size and validates every entry, and it isolates and reports faulty entries.
- Grouping: entries that share a `Section` or an application-specific `LangSecRef` (for example
  Google Chrome or Opera GX) become one source with one option per entry. Entries under the
  generic groups (Applications, Internet, Multimedia, Utilities, Windows) become one source each.
  Every community source id starts with `winapp2_`.
- Deduplication: a community source is dropped when it names an application that CleanerML
  already covers (for example `Google Chrome` or `Discord`), so no application appears twice.
- `flushr-core` rule model gains two optional parts that CleanerML never sets:
  - **Detection** per option: a registry key or a path pattern. The option is present only when
    one of them matches.
  - **Exclusions** per action: paths, optionally limited to file-name patterns, that a scan must
    never yield.
  `RuleSet` gains a merge that keeps cleaners sorted and ids unique.
- `flushr-scan` evaluates detection and exclusions.
- The source catalog accepts community sources. Each gets a category from its group and is
  marked as community. Its options are never on by default. An option with a winapp2 `Warning`
  carries `IRREVERSIBLE` (caution).
- CLI: `flushr catalog --winapp2 <FILE>` and `flushr scan --winapp2 <FILE>` load a local
  winapp2.ini alongside the shipped rules.
- Out of scope: downloading winapp2.ini, storing it and the Settings → *Community cleaners*
  switch. They go to a follow-up issue tied to the settings change. No winapp2 data is
  committed to the repository (CC BY-SA 4.0); tests use fixtures written for flushr.

## Capabilities

### New Capabilities
- `winapp2-rules`: parsing winapp2.ini into the rule model, its validation, grouping into
  sources and deduplication against CleanerML.

### Modified Capabilities
- `scan-engine`: options with detection yield nothing unless detected; exclusions remove
  matching items.
- `source-catalog`: community sources with derived category, never-on defaults and warning-based
  risk.

## Impact

- Crates: `flushr-winapp2` (new code; deps `flushr-core`, `thiserror`), `flushr-core` (rules model:
  `Detection`, `Exclusion`, `RuleSet::merge`; catalog: community sources), `flushr-scan`
  (detection, exclusions), `flushr-cli` (`--winapp2` flags).
- CleanerML loader sets the new fields to empty; its behaviour does not change.
- Docs: README, docs/architecture.md, crate README.
- No new third-party dependencies.
