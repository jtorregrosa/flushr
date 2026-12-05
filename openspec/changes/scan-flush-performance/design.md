## Context

Baseline on the owner's machine (release, 16 logical cores, warm cache, Expert mode, Deep scan on). Scan figures come from `flushr scan --timings`; flush figures from `crates/flushr-clean/tests/perf.rs` (synthetic tree in a temporary folder: 4,000 folders × 5 files, one `walk.all` option).

| What | Time |
|---|---|
| Full scan | 12.5 s |
| `deepscan` alone (walk of the profile: 1.55 M files, 442 k folders) | 9.1 s |
| `system` alone (`system/tmp`: 279 k files, 223 k folders) | 4.1 s |
| `android_studio` alone (`gradle_cache`: 78 k files, 55 k folders) | 0.9 s |
| Each deep option filtering the shared listing | 0.3–0.5 s |
| Flush of 24 k items, dry run / execute | 1.2 s / 4.3 s |

A count-only walk of the profile (no allocation of results) takes the same 8 s as the real walk: the cost is opening 442 k folders, not building the listing. 32 threads walk it in 7.4 s against 8.5 s with 16.

## Findings, ranked by value

| # | Finding | Impact | Effort | Decision |
|---|---|---|---|---|
| 1 | Flush runs the items of one option one at a time (about 5.5 k items/s) | Flushing `%Temp%` (~500 k items) takes about 90 s | Medium | Fix |
| 2 | The Deep scan toggle does not change the scan | Its walk is ~8 s of the 12.5 s | Low | Fix (owner request) |
| 3 | Folders inside the deep root are walked twice (`%Temp%`, `.gradle`, …) | ~5 s of contended walking | Medium | Fix |
| 4 | Each deep action clones the 1.5 M-entry listing before filtering | 12 × 1.5 M path copies, ~0.5–1 s and memory spikes | Low | Fix |
| 5 | Pools sized to cores while walks and deletions wait on I/O | A 2 × pool walked the bare profile 13 % faster, but whole scans gained ~4 % (noise) and dry runs got slower | Low | Measured, not done |
| 5b | Every item is re-validated by opening it (`symlink_metadata`, ~40 µs serial, ~14 µs with 16 threads: the file system serialises opens) | Most of a dry run | Low | Fix: one listing per folder |
| 6 | Starting a flush clones the whole report (480 k items) under the state lock | ~100 ms of UI lock, a second copy in memory | Low | Fix |
| 7 | After a flush the app rescans everything | A full scan after every flush | Medium | Follow-up: needs a rule for options that share items |
| 8 | `std::fs::read_dir` instead of `NtQueryDirectoryFile` / `FindExInfoBasic` | Small: folders average 3.5 entries, so the per-folder open dominates | High (`unsafe` outside the allowed layer) | Not done |
| 9 | Deduplication keys allocate 2–3 strings per item | ~50–100 ms per full scan | Low | Not done; below noise |

## Decisions

1. **Parallel items, folders last.** `run_option` splits the items: files and links that are deleted run in parallel; an `Edit` or `Modify` item (and registry or native items) is a barrier that runs alone, in plan order, after the parallel batch before it; folders are collected and removed after every other item, grouped by depth, deepest first, each group in parallel. Within a batch, items are grouped by parent folder: the link check of the ancestors runs once per folder (with a per-split cache), and a folder with several items is listed once so each item is re-validated from the listing (the same `symlink_metadata`-style data: the entry itself, links not followed). An item missing from the listing (another spelling, or gone) falls back to its own `symlink_metadata`. A folder never contains another folder of the same depth, so a group has no order inside it. Removal of a folder still requires it to be empty, so the result is the same as the sequential order. Results are folded in plan order, so reports stay deterministic.
2. **Claims instead of a lazy cache.** Before the fork-join, the scanner expands the walk roots of the plain options that will run (`walk.*` actions after variable expansion and globbing) and keeps those inside a deep root, as lower-case paths, dropping roots inside another claimed root. The deep walk does not enter a claimed folder. Plain walks of a claimed root put their listing in a shared map. After the join, each claimed root is merged into the deep listing from that map; a claimed root nobody walked (option not detected, unexpected error) is walked then. No thread waits on another, and the deep listing holds the same files as before. Order inside the listing changes (claimed subtrees come last), which deep options do not depend on: each keeps its own order of discovery.
3. **Filter by reference.** `Searcher::deep` hands `&Found` to a predicate and clones only what passes the action's filter and exclusions.
4. **No dedicated pools.** Both engines keep rayon's global pool (one thread per core); see finding 5.
5. **Deep options that are off.** `State::begin_scan` lists every option except the deep options that the remembered selections leave off (the whole source off, or the option off). The view treats an option missing from the report as *not scanned*: unknown size, and the source detail gains `· not scanned`. Such a source stays listed although the report has nothing for it. The flush already ignores options without items.
6. **Shared report.** `State` keeps `Arc<ScanReport>`; `FlushJob` holds a clone of the `Arc`.

## Risks

- Parallel deletion changes the order in which files of one option disappear. Nothing depends on it: re-validation is per item and folders still go last.
- Claimed roots are matched by lower-case path. A root spelled differently (8.3 short names) is not recognised and is walked twice, as before.

## Results

Same machine and method as the baseline.

| What | Before | After |
|---|---|---|
| Full scan, Deep scan on | 12.5 s | 9.2–10.5 s |
| Full scan, Deep scan off | 12.5 s (the toggle did not apply) | 5.1 s (bound by `system/tmp`: 223 k folders) |
| Flush of 24 k items, dry run | 1.2 s | 0.32 s |
| Flush of 24 k items, execute | 4.3 s | 1.08 s |

With Deep scan on, the scan is now bound by one walk of the profile (442 k folders): the plain walks of `%Temp%` and `.gradle` are that walk. The remaining lever is the cost of opening each folder (finding 8).
