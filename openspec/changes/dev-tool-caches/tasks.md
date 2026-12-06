# Tasks

## 1. Rules

- [x] 1.1 Add the 18 cleaners in `crates/flushr-cleanerml/rules/` with labels, descriptions, warnings and running detectors.
- [x] 1.2 Update the embedded file count, the Windows cleaner bound and the shipped-rules snapshot; add tests that every developer cleaner ships, loads without unsupported commands and never names a forbidden folder.

## 2. Catalog

- [x] 2.1 Add catalog rows (category `dev`, `LOSES DOWNLOADS` or `SLOW`) and check completeness with the catalog tests.

## 3. Checks

- [x] 3.1 Scan the new sources on the development machine (read-only) and compare with the spike's measurements.
- [x] 3.2 Add scan tests: Cargo keeps `bin`, Poetry keeps `virtualenvs`.
- [x] 3.3 Run `pwsh scripts/ci.ps1` and verify it is green.
