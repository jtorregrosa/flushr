## Why

The top bar shows a search field with `Ctrl K` that does nothing yet. The design promises a keyboard-only way to jump to any source and run any action without leaving the keys. This change builds that palette (issue #12).

## What Changes

- A command palette opens with `Ctrl K` (`Cmd K`) or a click on the top-bar search field, from the Clean view and from Settings. It shows a scrim and a 560 px panel with a search input, an `Esc` hint and results grouped as *Sources* and *Actions*.
- Search is fuzzy: letters typed in order match the label and detail of sources, options and actions, best matches first. With an empty query the panel lists the actions and the first sources.
- Keyboard only: `Up`/`Down` move the highlight (wrapping), `Enter` runs it, `Esc` closes, `Tab` stays inside the panel. Opening moves focus to the input; closing returns it to where it was.
- A source result reveals the source: the palette closes, the Clean view shows, the source row expands and takes focus. An option result reveals its source the same way.
- Actions: *Scan again*, *Flush selection* (`Ctrl ⏎`), *Dry run* (`Shift Ctrl ⏎`), *Open Settings* (`Ctrl ,`) or *Back to the Clean view*, *Switch theme*. Actions that cannot run now are not listed: no flush while scanning or flushing or when nothing is selected, and no direct flush of a receipt with irreversible items (those need the hold in the receipt).
- The palette never changes a selection and never deletes anything by itself.

Out of scope: flushing a single source from the palette and the receipt history shown in the Figma sketch (neither exists in the product yet), first run (#13).

## Capabilities

### New Capabilities

- `command-palette`: the keyboard palette, its search and its actions.

### Modified Capabilities

- none (the top-bar field becomes the entry point; the Clean view and Settings are unchanged).

## Impact

- `ui`: new `CommandPalette` component and a pure `palette` module (fuzzy match, entries); `ViewStore` gains palette state and `reveal`; `CommandField` becomes a button; `App.svelte` wires `Ctrl K`; Vitest and Playwright tests.
- Docs: README status and `docs/architecture.md` palette section.
- No Rust or IPC change.
