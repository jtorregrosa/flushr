## Why

The Clean view ends at an announced intent: Ctrl+Enter only fires an event. Nothing is deleted from the app yet. This change connects the flush engine to the UI and designs the moments around it: confirming a risky flush, watching the receipt print while files go, and reading the sealed receipt afterwards, including what could not be removed.

## What Changes

- `flushr-app` runs a flush in the background: it plans from the current selection and the latest scan, re-checks running applications right before acting, honours the cookies-to-keep list and the protected-path denylist, and streams progress as events. A flush can be cancelled, rehearsed as a dry run, and retried for the sources that were skipped.
- The Clean view model gains the `flushing`, `done` and `error` states with the figures, sentence, receipt lines and status text from the Figma screens.
- Flush button: a risky receipt (any selected option tagged `IRREVERSIBLE`) is confirmed by holding the button 1.5 s (or holding Ctrl+Enter), or by typing `flush` when Settings choose *Type to confirm*. Safe receipts flush at once.
- Flushing: the list is locked, the counter rolls up (steps, not motion, under reduced motion), the receipt prints one line per option as it finishes, Esc or the button cancels.
- Done and Error: sealed receipt, highlighter on the freed figure, files removed and time, what is left, skipped sources with their reason and a retry action; *Scan again* returns to the Clean view with fresh numbers.
- A completed flush rescans automatically so the list shows what is left.

Out of scope: the Settings screen itself (#11), the command palette (#12), first-run (#13), and the close-after-flush behaviour beyond reading the setting.

## Capabilities

### New Capabilities

- `flush-view`: confirming, running, cancelling and reviewing a flush in the desktop app.

### Modified Capabilities

- none (the Clean view's keyboard intents become real flush requests; their specified behaviour does not change)

## Impact

- `crates/flushr-app`: `flush` module, state/view/commands/events, regenerated `bindings.ts`.
- `ui`: store, API (Tauri and demo), Hero, Receipt, SourceList, StatusBar, new hold-to-confirm control; Vitest and Playwright tests.
- Docs: README status, `docs/architecture.md`.
