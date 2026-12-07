# Proposal

## Why

In the top bar the owner reads the mark better after the name: the name opens the bar, and the mark closes the lockup with the pixels breaking off to the right, towards the rest of the bar. The brand lockups for docs keep the mark first; only the top bar changes.

## What Changes

- The top-bar lockup puts the name first and the mark after it, on the same baseline, with the same gap the lockup already uses (about 3.4 px between the name and the bars, the mark on whole pixels).
- `docs/design/brand/lockup-topbar.svg` and `BrandLockup.svelte` move together; the motions are unchanged (every part animates in its own box).
- The lockup lets the pixels travel past its right edge, since they now sit at that edge.
- DESIGN.md §9 records the top-bar order; FIGMA.md notes the Figma top bar to re-import.

## Capabilities

### New Capabilities

### Modified Capabilities

- `app-identity`: the Top bar mark requirement says the top bar shows the name followed by the mark.

## Impact

- `docs/design/brand/lockup-topbar.svg`, `ui/src/lib/components/BrandLockup.svelte` and its test.
- `docs/design/DESIGN.md` §9, `docs/design/FIGMA.md` (Topbar lockup `41:4613`).
- No backend or binding change.
