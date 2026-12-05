## Why

The engine (rules, scan, catalog, flush, settings) works from the command line, but the desktop app still shows a placeholder. The Clean view is the product: one screen that measures what can go, lets the owner pick sources, and shows the receipt before anything is deleted (DESIGN.md §5–6, Figma *Screens → Clean / Scanning / Empty*).

## What Changes

- `flushr-app` gains a view-model (`view` module, no Tauri types) that turns the catalog, the latest scan report and the remembered selections into a serialisable `CleanView`: sources grouped by category with derived row toggles, per-option sizes, category totals, the selected total and the notices (sources that need administrator rights, sources blocked by a running app).
- Typed IPC (tauri-specta): commands `get_view`, `start_scan`, `cancel_scan`, `set_source`, `set_option`, `set_theme`, `restart_elevated`; events `ScanProgress` and `ViewChanged`. Selections are saved to `selections.json` after every change; the theme to `settings.toml`.
- The app scans automatically at start-up on a background thread; progress events let the hero count up while sources finish.
- Svelte UI for the Clean view built from the Figma components: Topbar (brand, command field placeholder, Settings), Hero (eyebrow, `figure/xl` total, sentence, spill bar with hatched unselected part, legend), grouped source list (GroupHeader, SourceLine with derived toggle, inline expansion with OptionLine, one row expanded at a time), Receipt panel (tear edge, by-category lines, total, Flush button, dry-run hint), Notice row (*Restart as administrator*), Statusbar (Ready / Busy / Error). Paper and Ink themes from `tokens.css`; reduced motion honoured.
- Keyboard: arrow keys move between rows, Space toggles, Enter expands/collapses, Ctrl+Enter triggers Flush (wired to the flushing flow in `flushing-and-done`, #10; here it only emits the intent).
- A small `api` layer in the UI with a Tauri implementation and an in-memory demo implementation used by `vite preview`, component tests and the Playwright smoke test.

Out of scope: hold-to-confirm, flushing, Done and Error screens (#10), Settings view (#11), command palette behaviour (#12; the command field is shown but inert), first run (#13).

## Capabilities

### New Capabilities
- `clean-view`: the main window's Clean view — view-model, IPC surface, scan lifecycle, selection behaviour, layout states and keyboard use.

### Modified Capabilities
- none (the desktop shell, catalog and settings behaviour are reused unchanged).

## Impact

- `crates/flushr-app`: new modules `view`, `state`, `ipc`; depends on `flushr-core`, `flushr-cleanerml`, `flushr-scan`, `flushr-clean` (elevation, running apps), `flushr-settings`, `flushr-winapp2` (stored community sources).
- `ui/`: new components under `src/lib/components/`, `src/lib/api/`, stores; dev dependencies `@testing-library/svelte`, `jsdom`, `@playwright/test`.
- CI: UI job installs Playwright Chromium and runs the smoke test; bindings drift check covers the new commands and events.
