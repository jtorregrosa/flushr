## 1. Backend

- [x] 1.1 `AppState::refresh_running(running) -> bool`: store a fresh running set only when a report exists and no scan or flush runs; return whether it changed. Unit tests.
- [x] 1.2 `refresh_running` command (tauri-specta) that detects outside the lock and returns `Option<CleanView>`; register it and regenerate `ui/src/lib/bindings.ts`.

## 2. UI

- [x] 2.1 API layer: `refreshRunning()` in `types.ts`, `tauri.ts` and the demo API.
- [x] 2.2 View store: `refreshRunning()` applies a returned view.
- [x] 2.3 `App.svelte`: check on window focus and every 3 seconds while the view is ready and the page visible. Test with fake timers (`ui/src/lib/running.test.ts`).

## 3. Docs and checks

- [x] 3.1 DESIGN.md: say the *SKIPPED* notice follows the applications that run now.
- [x] 3.2 `pwsh scripts/ci.ps1` green.
