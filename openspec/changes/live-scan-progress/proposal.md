## Why

When the owner presses *Scan*, the hero sits at `0 B` and then jumps to the final total: there is no way to tell how far the scan is or what it is reading. The backend already emits a progress event per finished option, but the UI keeps it apart from the view it draws, and the event says nothing about where the scan is. Large options (a browser cache with tens of thousands of files) also stay silent until they end.

## What Changes

- **Progress reaches the screen.** Each progress event updates the hero figure, the progress bar, the *N of M options scanned* label, the sentence and the status bar while the scan runs.
- **Where the scan is.** Progress carries the source and option being read. The hero sentence reads *Reading Google Chrome · Cache — 3,208 files so far.* (the Scanning screen in Figma already shows this sentence) and the row of that source shows a busy dot next to its size.
- **Counts inside an option.** The scanner emits an in-progress event at most every 100 ms while an option collects items, so the figures move during long walks too.
- **Throttled IPC.** The app sends at most one progress event every 80 ms, plus a last one when the scan goes quiet, so a fast scan does not flood the WebView.

## Capabilities

### Modified Capabilities
- `scan-engine`: an in-progress event per option, throttled to 100 ms.
- `clean-view`: progress names the current source and option and updates the view live.

## Impact

- `crates/flushr-scan`: `ScanEvent::OptionProgress`, `Collector` reports while it collects.
- `crates/flushr-app`: `scan::run` forwards started, progress and finished updates; `State` tracks the options in flight; `Progress` gains `source`, `sourceLabel`, `option`, `sentence` and `status`; `commands::spawn_scan` throttles.
- `ui/`: `ViewStore` merges progress into the view; `SourceLine` busy dot; demo API emits the current source; regenerated `bindings.ts`.
- No new feature beyond BleachBit's own behaviour: BleachBit's GUI also shows the file being scanned in its status line.
