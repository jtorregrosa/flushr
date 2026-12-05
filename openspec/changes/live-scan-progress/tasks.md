## 1. Scanner

- [x] 1.1 `ScanEvent::OptionProgress` and a reporter in `Collector` (every 64 items, 100 ms)
- [x] 1.2 Test: a long walk emits in-progress events between started and finished

## 2. App

- [x] 2.1 `scan::run` forwards `ScanUpdate::{Started, Progress, Finished, Tick}`
- [x] 2.2 `State` tracks options in flight; `Progress` gains source, labels, sentence and status
- [x] 2.3 `spawn_scan` throttles `ScanProgress` to 80 ms
- [x] 2.4 Tests for the state and `scan::run`; regenerate bindings

## 3. UI

- [x] 3.1 `ViewStore` merges progress into the view
- [x] 3.2 Busy dot on the row being read
- [x] 3.3 Demo API emits the current source; unit and e2e tests

## 4. Wrap up

- [x] 4.1 DESIGN.md / FIGMA.md and the Figma Scanning screens
- [x] 4.2 `pwsh scripts/ci.ps1` green; check in the app
