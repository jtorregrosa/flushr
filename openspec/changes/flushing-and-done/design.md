## Context

`flushr-clean` already plans and executes deletions with events, cancellation and a dry run; the CLI wires it. The desktop app has the scan and the Clean view but nothing past the announced intent. Figma defines four screens around the flush: Confirm risky, Flushing, Done and Error (see `docs/design/FIGMA.md`).

## Goals / Non-Goals

**Goals**

- One flush path for the app: same `DeletionPlan`, same safety checks as the CLI.
- The backend decides what is safe; the UI only asks and displays.
- Every state of the four screens is reachable with the demo API so it can be tested without Tauri.

**Non-Goals**

- A second flush engine, deleting through the UI process outside `flushr-clean`, killing processes.
- Settings UI, command palette, first-run.

## Decisions

### D1. The flush lives in `State`, the view carries a `flush` section

`State` holds the running or finished flush (cancel token, live progress, the last `FlushReport`, timings). `CleanView.state` gains `flushing`, `done` and `error`; a new optional `flush` section carries what those screens print: the figure, the sentence, the eyebrow and meta text, the receipt lines, and the actions. The UI renders from it and never derives flush numbers itself.

### D2. A `flush` module mirrors `scan`

`flush::run(job, facilities, on_event)` runs on the calling thread like `scan::run`, so the IPC layer spawns the thread and tests drive it with a temp folder, a memory registry and no native ops. The job is built by `State::begin_flush` from the saved selection and the latest scan; nothing outside the scan is ever planned.

### D3. Safety is re-checked in the backend

- `start_flush` takes `confirmed`. A receipt with any selected `IRREVERSIBLE` option is refused unless `confirmed` is true. The UI sends it only after a completed hold or typed confirmation.
- Running applications are detected again right before executing (as the CLI does), so a browser opened after the scan is skipped.
- The keep list is loaded when the flush starts; an unreadable list makes cookie items fail and the sentence says so.
- Protected paths come from `ProtectedPaths::for_windows`.
- No flush runs while a scan or another flush runs. A dry run never changes the receipt's remembered selection or triggers a rescan.

### D4. Progress is per option, the counter is derived

`FlushEvent::OptionFinished` carries freed bytes and items. The state accumulates them, formats them in the configured units and sends the new view as a `ViewChanged` event; the hero figure is `freed of planned` and the percentage is `freed / planned` bytes (or items when the plan frees no bytes). Events are throttled to what the engine produces (one per option), which is enough for a rolling counter; the UI interpolates between them unless reduced motion is on.

### D5. Retry re-plans only what was skipped

Blocked sources (application running) and options with failures are the retry set. `retry_flush` builds a new job limited to those options against the current selection, and the same confirmation rules apply. If nothing was skipped there is no retry action.

### D6. A finished flush rescans

After a non-dry flush the app starts a scan, so *Done* shows what is left. Until it completes the Done screen keeps the sealed receipt and shows the left-over as pending. *Scan again* is the explicit way to return to the Clean view; any selection change also returns to it.

### D7. Confirmation control in the UI

A `HoldButton` handles pointer and keyboard holds (button focused with Space/Enter, or Ctrl+Enter anywhere), fills a 4 px progress bar and counts the label down. Releasing early cancels. Under `prefers-reduced-motion` the bar steps in quarters and the counter steps by whole tenths. With *Type to confirm* the button opens an inline field that enables the flush only when it holds `flush`. The hold duration is 1500 ms (a prop, so tests use a short one).

## Risks / Trade-offs

- A long plan emits few events (one per option). Acceptable: the counter interpolates, and options are small relative to the whole.
- Rescanning right after a flush costs a few seconds; showing stale numbers would be worse.
- `confirmed` is a convention between UI and backend, not a security boundary; the real protections are the denylist, re-validation and running checks inside the engine.
