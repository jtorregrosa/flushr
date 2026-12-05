## 1. Window

- [x] 1.1 `decorations: false` in `tauri.conf.json`; window permissions in `capabilities/default.json`
- [x] 1.2 Topbar drag region and minimize / maximize-restore / close buttons (hidden outside Tauri)

## 2. Manual scan

- [x] 2.1 Remove the startup scan from `lib.rs`
- [x] 2.2 `ViewState::Idle`, sentence and status; cancelled first scan returns to Idle
- [x] 2.3 Rescan after Settings only when a report exists
- [x] 2.4 Presence check (`Scanner::present`, BleachBit `auto_hide`) at startup; idle list shows installed apps; first-run browsers from it
- [x] 2.5 UI: Hero, Receipt Scan button, SourceList, palette, demo API; regenerate bindings

## 3. Toggle

- [x] 3.1 10 px knob centered in the track

- [x] 3.2 Source row click expands; toggle click switches (24×24 hit area); DESIGN.md updated

## 4. Verify

- [x] 4.1 Tests updated and added; `pwsh scripts/ci.ps1` green
- [x] 4.2 Check in the running app

## 5. Figma

- [x] 5.1 Toggle knob 10 px with a 3 px inset in every variant
- [x] 5.2 Topbar caption buttons (minimize, maximize, close)
- [x] 5.3 `Not scanned` screens (Paper and Ink); FIGMA.md updated
