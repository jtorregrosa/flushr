## Why

The owner asked for two things: the *Deep scan* toggle should also keep it out of the scan, and a thorough performance review of scanning and flushing, with the findings ranked by value and fixed.

Measured on the owner's machine (release build, 16 threads, warm cache, Expert mode with Deep scan):

- A full scan takes **12.5 s**. Deep scan walks the whole profile (1.55 M files in 442 k folders, about 8 s on its own) while `system/tmp` (279 k files in 223 k folders) and `android_studio/gradle_cache` (78 k files in 55 k folders) walk folders that the deep walk lists again. Each deep action clones the 1.5 M-entry listing before filtering it.
- A flush removes the items of one option one at a time: 24 k items (4 k folders × 5 files) take **4.3 s**, a dry run 1.2 s. `%Temp%` alone (about 500 k items) would take about 90 s.

## What Changes

- **Deep scan off means not scanned.** The app leaves deep options that are off out of the scan. Their rows read *not scanned* with an unknown size until a scan runs with them on; they stay listed so they can be turned on.
- **Parallel flush within an option.** Files and links of an option are removed in parallel; folders are removed afterwards, deepest first, in parallel per level; edits and row cleaners keep their order. Items are re-validated from one listing of their folder instead of opening each file. Cancellation, re-validation, link and protection checks are otherwise unchanged.
- **Walk each folder once.** Walk roots of plain options that lie inside a deep root are claimed before the scan: the deep walk skips them and takes their files from the plain options' own walks.
- **Deep filters read the listing by reference** and copy only the entries they keep.
- **No report copy per flush.** The app shares the scan report with the flush job instead of cloning every item under the state lock.
- **`flushr scan --timings`** also lists the 15 slowest options, so regressions can be measured.

No new user-facing behaviour beyond BleachBit except the *not scanned* state of a deep option that is off (BleachBit has no separate scan step).

## Capabilities

### Modified Capabilities
- `scan-engine`: shared walks between plain and deep searches; `--timings` lists the slowest options.
- `flush-engine`: items of one option run in parallel with folders last.
- `clean-view`: deep options that are off are not scanned and read *not scanned*.

## Impact

- `crates/flushr-scan`: `search` (claims, shared listings, deep filter by reference), `scanner` (claim step).
- `crates/flushr-clean`: `execute` (parallel items, folder levels, validation from folder listings).
- `crates/flushr-app`: `state::begin_scan` selection, `view::build` not-scanned options, `Arc<ScanReport>` in flush jobs.
- `crates/flushr-cli`: `scan --timings`.
