## 1. Flush

- [x] 1.1 Parallel files and links per option, barriers for edits and row cleaners, folders last by depth
- [x] 1.2 Re-validate from one listing per folder; ignored timing test in `tests/perf.rs` (a 2 × pool was measured and dropped)
- [x] 1.3 Tests: large cache, folder with unplanned content, result order

## 2. Scan

- [x] 2.1 Deep filters by reference
- [x] 2.2 Claimed walk roots: deep walk skips them, plain walks share their listings, fallback walk after the join
- [x] 2.3 Scan pool of 2 × cores: measured (~4 %, noise) and dropped
- [x] 2.4 Tests: walk inside a deep root yields the same items, unwalked claim falls back
- [x] 2.5 `flushr scan --timings` lists the slowest options

## 3. App

- [x] 3.1 `begin_scan` leaves out deep options that are off
- [x] 3.2 View: options missing from the report read *not scanned*; their source stays listed
- [x] 3.3 `Arc<ScanReport>` shared with flush jobs
- [x] 3.4 Tests: selection without deep options, not-scanned view

## 4. Wrap up

- [x] 4.1 Measure again (CLI scan, flush timing test, app); record the figures in the PR
- [x] 4.2 `pwsh scripts/ci.ps1` green
