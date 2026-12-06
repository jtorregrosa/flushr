## 1. Scan

- [x] 1.1 `model.rs`: `SharedLinks` and `Holder`; `ScanReport.shared`; totals add groups; `retain_artifacts` drops groups of dropped artifacts; a helper that sums the groups whose holders are all on
- [x] 1.2 `scanner.rs`: links counted per holder; an artifact counts its own linked files; spreads leave the option and merge into groups after the join; tests for two options, two artifacts, an artifact's own links and paths seen twice

## 2. Consumers

- [x] 2.1 `view.rs`: the receipt, category and first holder's row add groups whose holders are all on; tests
- [x] 2.2 `flushr scan`: total includes groups; `--json` lists them
- [x] 2.3 `execute.rs`: dry run counts linked files with the tally; test over two options

## 3. Checks

- [x] 3.1 `pwsh scripts/ci.ps1` green
