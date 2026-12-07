# Design

## Context

The top-bar lockup is `docs/design/brand/lockup-topbar.svg`, inlined by `BrandLockup.svelte` with the mark split into parts for the motions. Today the mark sits at x 0–28 and the name starts at x 31 (its first ink at about 31.4), 19 px of artwork in a `0 -1 78.48 21` view box.

## Decisions

- **Name at x 0, mark at x 51.** The name's last ink (the arm of `r`) ends at 47.6 px; the mark starts at 51, a whole pixel, leaving 3.4 px, the gap the lockup already had between the last square and `f`. The view box becomes `0 -1 79 21`.
- **Move groups, not coordinates.** The mark keeps its own coordinates inside a `translate(51 0)` group, in the file and in the component, so the pixel-fitted geometry and the test that compares the component's rects with the file stay as they are. Every animated part uses `transform-box: fill-box`, so the group translation does not shift any transform origin.
- **Overflow visible.** The squares travel right by `--travel` (5 px) in Scan and Flush; at the right edge they would be clipped by the SVG box, so the lockup sets `overflow: visible`. The top bar has its gap before the command field, so they never touch it.
- **Top bar only.** The paper, ink and mono lockups for docs keep the mark first; the top bar is the only place the name leads. If the owner wants the same order everywhere, it is a follow-up.

## Risks / Trade-offs

- Figma's top bar (`41:4613`) still shows the old order until it is re-imported; FIGMA.md records it as pending when the plugin is not connected.
