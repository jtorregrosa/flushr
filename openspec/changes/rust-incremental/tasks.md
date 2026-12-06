## 1. Scan

- [x] 1.1 A folder yields every distinct artifact its actions name; scan test with both Rust kinds
- [x] 1.2 `ScanReport` totals count nested artifacts once

## 2. Rules, catalog and app

- [x] 2.1 `rust_incremental` in `rules/projects.xml`; snapshot; catalog row `SLOW`, on
- [x] 2.2 `projects::chosen` skips a chosen artifact inside another chosen artifact of a selected kind; test; labels

## 3. Checks

- [x] 3.1 Owner's machine: scan only
- [x] 3.2 `pwsh scripts/ci.ps1` green
