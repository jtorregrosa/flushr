## Why

The top bar shows the flushr lockup as a still mark, while the app's own activity (indexing C:, scanning, flushing) is only told by the hero sentence and the status bar. The mark was drawn to move: the middle bar leaves the stack and breaks into pixels. Letting it follow the app's activity makes the brand carry meaning (work in progress, space leaving) without adding another indicator, and gives the app a short start-up moment.

## What Changes

- The top-bar lockup animates by app activity, in one colour, with CSS keyframes on its inline SVG (no animation library):
  - **Boot**, once when the window opens: the outer bars draw, the middle bar slides out, the four pixels (step and three squares) break off in order, the name fades in.
  - **Index**, while a volume is indexed: bars and pixels dim in a slow wave, top to bottom.
  - **Scan**, while a scan runs: the four pixels leave the stack one after another in pixel steps and come back.
  - **Flush**, while a flush runs: the pixels, then the bar in blocks, break off from the outside in; the bar regrows in one piece and the pixels return.
  - **Done**, once when a flush finishes: the pixels go, the middle bar steps back into three equal bars, then the mark returns to rest.
  - **Rest** otherwise: the still lockup of today.
- With `prefers-reduced-motion`, nothing moves: Boot and Done are skipped, and Index, Scan and Flush only fade the four pixels in turn.
- The scan progress sent to the UI names the volume being indexed (`Progress.indexing`), so the UI does not read it from the status text.

## Capabilities

### New Capabilities

### Modified Capabilities

- `app-identity`: the top-bar mark follows the app's activity, and honours reduced motion.

## Impact

- `ui/src/lib/components/BrandLockup.svelte`: split into animatable parts, a `motion` prop and the keyframes.
- `ui/src/lib/brand.ts` (new): maps the view state and scan progress to a motion.
- `Topbar.svelte`, `App.svelte`: pass the motion through.
- `crates/flushr-app/src/view.rs`: `Progress.indexing`; `ui/src/lib/bindings.ts` regenerated; `ui/src/lib/api/demo.ts` fills the new field.
- `docs/design/DESIGN.md` §9 Brand: a Motion part.
- No new dependency.
