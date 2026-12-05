## 1. Settings and view model

- [ ] 1.1 `flushr-settings`: `general.first_run_done` and `general.main_browser`; defaults test updated
- [ ] 1.2 `flushr-app`: `CleanView.firstRun`, main browser first in its group, unit tests; regenerate `bindings.ts`

## 2. UI

- [ ] 2.1 Store: first-run actions (`chooseBrowser`, `chooseSessions`, `setExpert`, `finishFirstRun`); demo API with `?demo=firstrun`
- [ ] 2.2 `FirstRunPanel` replacing the source list while `firstRun` is present; Continue button; Scanning hero text

## 3. Tests and docs

- [ ] 3.1 Vitest for the panel and the store; Playwright first-run flow
- [ ] 3.2 README and `docs/architecture.md`

## 4. Wrap-up

- [ ] 4.1 `pwsh scripts/ci.ps1` green
- [ ] 4.2 PR with screenshots of Paper and Ink
