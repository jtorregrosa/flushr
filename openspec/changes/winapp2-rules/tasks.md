## 1. Rule model

- [x] 1.1 `flushr-core::rules`: `Detection`, `Exclusion`, `CleanerOption::detect`, `Filter::exclude`, `RuleSet::merge`; unit tests for merge (sorted, duplicates dropped and returned)
- [x] 1.2 CleanerML converter and existing tests set the new fields empty; `cargo nextest run -p flushr-cleanerml` unchanged

## 2. winapp2 parser and translation

- [x] 2.1 `flushr-winapp2::ini`: line parser with BOM, CRLF, comments, version header, numbered case-insensitive keys, duplicate entries, size cap; tests
- [x] 2.2 `translate`: path rewrite and validation, FileKey matrix, RegKey with hive check, ExcludeKey FILE/PATH/REG, Detect/DetectFile/SpecialDetect/DetectOS, Warning, Default; table-driven tests and one test per issue reason
- [x] 2.3 Grouping, ids, categories and dedupe against a shipped `RuleSet`; `load()` returning `Community`; tests including Chrome (3029) and `Discord *` skipped, Thorium grouped, generic per-entry sources
- [x] 2.4 Ignored test reading `FLUSHR_WINAPP2` (counts and issues printed); crate README and rustdoc

## 3. Scanner

- [x] 3.1 Detection evaluation in `scan_option` (registry key, path pattern); integration tests with `MemoryRegistry` and temp folders
- [x] 3.2 Exclusions in the filter (folder and file-pattern forms); integration tests

## 4. Catalog and CLI

- [x] 4.1 `Source::community`, `Catalog::add_community` with warning risk and never-on defaults; unit tests
- [x] 4.2 `--winapp2 <FILE>` on `flushr catalog` and `flushr scan`; integration tests with a fixture file (community source listed, missing file → exit 2)
- [x] 4.3 Docs: README, docs/architecture.md, DESIGN.md note on community sources; follow-up issue for download, storage and the *Community cleaners* setting

## 5. Verification

- [x] 5.1 `pwsh scripts/ci.ps1` passes
- [x] 5.2 Load the current upstream winapp2.ini locally; report entries, sources, skipped and issues plus load and scan timings in the PR
