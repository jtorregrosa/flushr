## Why

With Expert mode on, a scan spent minutes in *Deep scan*: each of its 12 `search="deep"` actions walked the whole user profile on its own, in parallel, keeping a full listing in memory before filtering. BleachBit's `DeepScan` groups the deep searches by root and walks each root once, matching every search against each file. The owner also could not see the *Deep scan* row before the first scan: the presence check skipped deep searches, so the source looked not installed.

## What Changes

- **One walk for every deep action.** A scan lists the deep roots once and every deep action filters that listing. The walk runs alongside the other options (fork-join), and deep options read its listing when it is done. Walk problems are reported once.
- **Results keep rule order** although deep options finish last.
- **Deep scan is present before a scan.** The presence check counts a deep search as present without walking (the catalog already shows the source only in Expert mode, where roots exist).

No new behaviour beyond BleachBit: this is its own grouping of deep searches.

## Capabilities

### Modified Capabilities
- `scan-engine`: deep searches share one walk per scan; presence counts deep searches.

## Impact

- `crates/flushr-scan`: `search::DeepListing`, `Searcher::deep`, `Scanner::scan` split, `has_items`.
