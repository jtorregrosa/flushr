## 1. View-model and state (flushr-app)

- [x] 1.1 Add engine dependencies to `flushr-app`; `view` module with `CleanView` types and `build()` plus unit tests (totals, categories, detail, row risk, hidden absent sources, empty state, units, notices)
- [x] 1.2 `state` module: start-up loading (rules, community, catalog, settings, selections), selection changes saved to `selections.json`, theme saved; tests on a fixture state
- [ ] 1.3 Background scan with progress and cancellation; `ScanProgress` and `ViewChanged` events
- [ ] 1.4 IPC commands (`get_view`, `start_scan`, `cancel_scan`, `set_source`, `set_option`, `set_theme`, `restart_elevated`) registered with tauri-specta; regenerate `bindings.ts`

## 2. UI

- [ ] 2.1 `api` layer (Tauri + demo) and view state store
- [ ] 2.2 Shell components: Topbar, CommandField, Button, KeyHint, Statusbar with theme toggle
- [ ] 2.3 Hero with spill bar and legend; Scanning and Empty states
- [ ] 2.4 Source list: GroupHeader, SourceLine, OptionLine, Toggle, RiskTag; one expanded row; keyboard navigation
- [ ] 2.5 Receipt panel and Notice row (Restart as administrator); Ctrl+Enter intent
- [ ] 2.6 Reduced motion and Paper/Ink check against Figma screenshots

## 3. Tests and docs

- [ ] 3.1 vitest component tests (toggle, keyboard, receipt, formatting)
- [ ] 3.2 Playwright smoke test against `vite preview` (demo api); CI installs Chromium
- [ ] 3.3 Docs: README, docs/architecture.md (flushr-app row, IPC)

## 4. Verification

- [ ] 4.1 `pwsh scripts/ci.ps1` green
- [ ] 4.2 PR with screenshots of Paper and Ink
