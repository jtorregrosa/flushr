# Proposal

## Why

The top bar now puts the name before the mark (`topbar-name-first`), and the owner wants the same order everywhere, so the README and docs lockups read like the app.

## What Changes

- `lockup-paper.svg`, `lockup-ink.svg` and `lockup-mono.svg` put the name first (its first ink at x 0) and the mark after it, on the same baseline, with the same 134.6-unit ink gap the files had between the last square and `f`. The view box widens to `2946.1 × 739`, which also stops the old files clipping the end of `r`.
- DESIGN.md §9 states the lockup order once for every lockup; FIGMA.md notes the Figma lockups to re-import.

## Capabilities

### New Capabilities

### Modified Capabilities

None: the app-identity spec already covers the top bar; the docs lockups are brand assets, not app behaviour.

## Impact

- `docs/design/brand/lockup-{paper,ink,mono}.svg`, shown by the README.
- `docs/design/DESIGN.md` §9, `docs/design/FIGMA.md` (`lockups` `41:4956`).
