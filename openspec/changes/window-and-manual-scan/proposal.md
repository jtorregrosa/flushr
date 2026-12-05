## Why

The owner wants four fixes after using the app: the native Windows title bar clashes with the design system, the automatic scan at startup takes the decision of *when* to measure away from them, and the 28×16 toggle knob sits 2 px low because a 12 px knob is drawn in a 10 px slot, and a click on a source row switches it when the owner expects it to open.

## What Changes

- **Borderless window.** The main window drops the native decorations. The top bar becomes the title bar: it drags the window, double-click maximizes or restores, and it ends with minimize, maximize/restore and close buttons drawn with the design tokens. Resizing from the edges and the system shadow stay (Tauri handles undecorated resizing on Windows).
- **Manual scan.** The app no longer scans when the window opens. A new Clean view state, **Idle** (*not scanned*), shows until the owner asks for a scan from the receipt, the empty list or the command palette. A scan cancelled before any result returns to Idle (it used to stay in Scanning forever).
- Scans that follow an explicit action keep running on their own: after a real flush (to show what is left) and after a Settings change that rebuilds the sources, but only when a scan already ran.
- **Installed apps before any scan.** At startup a background presence check (BleachBit's `auto_hide`: stop at the first item of each cleaner, measure nothing) finds the installed apps; the list shows their rows and toggles with sizes `—`, so the owner chooses what to scan.
- **First run without a scan.** The browser question offers the installed browsers found by the presence check.
- **Row click expands.** A click on a source row expands or collapses it; only a click on its toggle switches it. Keyboard is unchanged (`Space` switches, `Enter` expands). The toggle keeps a 24×24 hit area. Option lines still switch on click.
- **Toggle knob.** The knob is 10 px, centered in the 28×16 track with the 2 px inset on every side.

## Capabilities

### Modified Capabilities
- `desktop-shell`: custom title bar and window controls.
- `clean-view`: scans start only on request; new Idle state.
- `first-run`: questions no longer wait for a scan.
- `settings-view`: catalog changes rescan only after a first scan.

## Impact

- `crates/flushr-scan`: `Scanner::present`.
- `crates/flushr-app`: `tauri.conf.json` (`decorations: false`), capabilities (window minimize, toggle-maximize, close, start-dragging, is-maximized), `lib.rs` (no scan at setup), `view.rs` (`ViewState::Idle`, browsers from the catalog), `commands.rs` (`after_settings`).
- `ui/`: `Topbar` window controls, `SourceLine` click, `Hero`, `Receipt`, `SourceList`, `palette.ts`, `Toggle`, demo API, regenerated `bindings.ts`.
- Figma: the Topbar component gains the window controls (follow-up in the file, recorded in design.md).
