## 1. Flush job and state (flushr-app)

- [x] 1.1 `flush` module: `FlushJob`, `run()` with progress callback; tests with temp folders (frees bytes, skips running app, keep list unreadable, cancel, dry run changes nothing)
- [x] 1.2 `State`: flush lifecycle (`begin_flush`, progress, `finish_flush`, cancel, retry set, dismiss); refusal of risky receipts without confirmation; one job at a time
- [x] 1.3 View model: `flushing`/`done`/`error` states and `flush` section (eyebrow, meta, figure, sentence, receipt lines, actions, status text); unit tests per state
- [x] 1.4 IPC: `start_flush`, `cancel_flush`, `retry_flush`, `dismiss_flush`; steps sent as `ViewChanged`; automatic rescan after a flush; regenerate `bindings.ts`

## 2. UI

- [x] 2.1 API layer (Tauri and demo) and store: flush state, hold progress, confirmation mode
- [x] 2.2 `HoldButton`: pointer and keyboard hold, countdown label, stepped under reduced motion, type-to-confirm variant
- [x] 2.3 Hero, SourceList lock, Receipt printing and Cancel, StatusBar states for Flushing, Done and Error
- [x] 2.4 Keyboard: Ctrl+Enter hold, Shift+Ctrl+Enter dry run, Esc cancels flush

## 3. Tests and docs

- [x] 3.1 Vitest: HoldButton timing, receipt/hero per state; Playwright: flush, risky hold, cancel, error and retry in the demo
- [x] 3.2 README status and `docs/architecture.md` flush section

## 4. Wrap-up

- [x] 4.1 `pwsh scripts/ci.ps1` green
- [x] 4.2 PR with screenshots of Flushing, Done and Error
