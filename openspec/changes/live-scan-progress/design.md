## Context

`Scanner::scan` runs options in parallel (rayon) and sends `OptionStarted` / `OptionFinished` on a crossbeam channel. `scan::run` (flushr-app) only forwarded `OptionFinished` as `(files, bytes)`; `State::option_scanned` added them up and `spawn_scan` emitted `ScanProgress` for every option. In the UI, `ViewStore` stored that event in `store.progress`, but the hero, spill bar and status bar read `view.progress`, `view.sentence` and `view.status`, which only change on `ViewChanged`, so only the final result was drawn.

## Decisions

1. **Merge progress into the view in the store.** On `ScanProgress`, while the view is Scanning, `ViewStore` replaces `view.progress`, `view.sentence` and `view.status` with the event's values. Components keep reading `view` and need no second source of truth. Rust formats the sentence and status (UI strings stay in one place).
2. **Current location = the most recently started option still running.** Options run in parallel, so several are in flight; naming the newest one gives a steady reading that moves forward. When it finishes, the newest remaining one takes over; with none in flight the sentence falls back to *Measuring what can go…*.
3. **In-option counts come from the collector.** `Collector` gets an optional reporter (sender, cleaner, option, last report time). After each new item it checks the clock every 64 items and sends `OptionProgress { files, bytes }` (cumulative for the option, same counting rules as `OptionFinished`) when 100 ms passed. The presence check has no reporter. State keeps per-option partial counts so the totals are finished options plus the partial counts of those in flight; `OptionFinished` replaces the partial count.
4. **Throttle in the app, not the scanner.** `spawn_scan` applies every update to `State` (cheap, under the mutex) but emits only if 80 ms passed since the last emit. `scan::run` calls the callback with a `Tick` when the channel is idle for 50 ms, so the last state is always sent.
5. **Row marker.** `Progress.source` is the cleaner id of the current option; `SourceLine` shows a 6 px `risk/caution` dot (the status bar's busy colour) before the size of that row. No new Figma component: it reuses the status dot. In Figma the Scanning screens get the new sentence and status text; the row dot is described in DESIGN.md §4 rather than drawn, because the rows there are instances of the Source row component and the dot is a transient scan marker, not a component state.

## Risks

- Calling `Instant::now()` in the collector: bounded to one call per 64 items.
- Labels: the catalog id may differ from the cleaner id for custom locations; lookup falls back to the raw id.
