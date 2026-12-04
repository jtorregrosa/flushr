## 1. System cleaner

- [x] 1.1 `build.rs` of `flushr-cleanerml` embeds `cleaners/*.xml` and `rules/*.xml` into one sorted table; duplicate file names fail the build; update the file-count unit test
- [x] 1.2 Write `crates/flushr-cleanerml/rules/system.xml` (`tmp`, `windows_tmp`, `logs`, `memory_dump`, `prefetch`, `muicache`) per design D1
- [x] 1.3 Update the shipped-rules snapshot and add a test for the `system` scenario; document `rules/` in the crate README

## 2. Catalog data and model

- [x] 2.1 Add `toml` to `flushr-core`; create `catalog` module with `Category`, `RiskTag`, `RiskLevel`, `Risk`, `CatalogData` (serde, `deny_unknown_fields`) and parsing tests
- [x] 2.2 Write `catalog.toml` covering every shipped cleaner (categories, risks, admin, expert) per design D3
- [x] 2.3 `Catalog::build` with `Source`, `SourceOption`, defaults and `CatalogIssue`s; unit tests with inline rule sets (unknown cleaner, stale entry, missing risk, defaults for admin/unsupported/expert)

## 3. Selection and presence

- [x] 3.1 `SourceSelection` and `Source` methods (`default_selection`, `is_on`, `set_row`, `set_option`, `detail`) with tests for every spec scenario
- [x] 3.2 `Catalog::visible` and `ScanReport::present_cleaners` with tests

## 4. CLI and docs

- [x] 4.1 `flushr catalog [--json]` with unit tests; integration tests in `crates/flushr-cli/tests/catalog.rs` (shipped data complete, Chrome risks/defaults, `system` first, exit code)
- [x] 4.2 DESIGN.md: `LOSES TABS` tag; README and `docs/architecture.md` mention the catalog; follow-up issue for native System options

## 5. Verification

- [x] 5.1 `pwsh scripts/ci.ps1` passes
- [x] 5.2 PR description lists every `danger` and `caution` entry for review
