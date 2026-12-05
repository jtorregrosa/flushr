## Context

Everything the palette needs is already in the UI: `CleanView` lists sources, options, sizes and categories; `ViewStore` has the actions (rescan, flush, settings, theme). The Figma frames (Command palette, Paper `11:4990`, Ink `12:6398`) define a scrim, a 560 px panel with a 48 px input row, 32 px section titles and 40 px result rows (label, detail, right-aligned meta; the highlighted row sits on `bg/sunken`).

## Goals / Non-Goals

**Goals:** a keyboard-only palette that finds any source or option and runs the common actions; accessible (dialog, combobox/listbox roles, focus trap and restore); no backend change.

**Non-Goals:** per-source flush, receipt history, command history or recent items, mouse-first design (clicking a result works but is not the focus).

## Decisions

**D1. Pure module.** `ui/src/lib/palette.ts` holds `fuzzy(query, text)` (case-insensitive subsequence match; score rewards a prefix, word starts and consecutive letters and penalises gaps; `null` when no match) and `entries(view, context)` which builds the result list. No DOM, so it is unit tested.

**D2. Entries.** Sources: one per `view.sources` row (label, detail `Category · detail`, meta size). Options: `Source · Option` with detail the category, meta the option size; options are listed only when the query is not empty and the option was found (size > 0) to keep the empty query short. Actions are a fixed list filtered by availability (D3). Results show at most 6 sources/options and all actions that match. Empty query: actions first, then the first 6 sources. Non-empty query: sources first, then actions, as in the design.

**D3. Availability.** *Scan again* needs no scan or flush running. *Flush selection* and *Dry run* need `canFlush`; *Flush selection* also needs a receipt without irreversible items (`!risky`). *Open Settings* shows on the Clean view, *Back to the Clean view* on Settings. *Switch theme* is always there. Running an action first leaves the Settings screen when the action belongs to the Clean view.

**D4. Store.** `ViewStore.palette = $state(false)`; `openPalette()`, `closePalette()`, `togglePalette()`; `reveal(sourceId)` closes Settings, sets `expanded` and asks the list to focus the row (`document.getElementById('row-source-<id>')` after a tick, which `SourceList` already uses for roving focus). Revealing while the list is locked (flushing, done, error) still scrolls and focuses but the row stays inert; that is fine.

**D5. Component.** `CommandPalette.svelte` renders a fixed scrim (`--overlay-scrim`) with `role="dialog" aria-modal="true" aria-label="Command palette"`, an input with `role="combobox" aria-expanded aria-controls aria-activedescendant`, and a `role="listbox"` of `role="option"` rows. It owns the query and the highlighted index; the index resets on every query change. It keeps the focus: `Tab` is prevented, pointer clicks on results run them, a click on the scrim closes. It records `document.activeElement` on mount and focuses it again when it unmounts.

**D6. Keyboard routing.** `App.svelte` handles `Ctrl/Cmd+K` first (toggle, works on both screens, `preventDefault`). While the palette is open every other global shortcut is ignored; `Esc` is handled by the palette so it does not cancel a flush behind it.

**D7. Topbar field.** `CommandField` becomes a `<button>` with the same look and `aria-haspopup="dialog"`; it opens the palette. The placeholder text is `Search sources or actions…`.

## Risks / Trade-offs

- Fuzzy ranking is simple on purpose; a small score function is enough for a few dozen sources.
- Focus restore targets the element focused before opening; if it was removed (for example the field button re-rendered) focus falls back to the body, which is harmless.
