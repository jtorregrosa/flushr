# Tasks

## 1. Indexing in the scan progress

- [x] 1.1 Add `indexing: Option<String>` to `Progress` in `crates/flushr-app/src/view.rs`, filled from `ScanCounts.indexing`; extend the state test that names the volume being indexed to check the field is set while indexing and cleared after; verify with `cargo nextest run -p flushr-app`.
- [x] 1.2 Regenerate `ui/src/lib/bindings.ts` and fill `indexing` in `ui/src/lib/api/demo.ts` (indexing `C:` for the first steps of the demo scan); verify with `pnpm check`.

## 2. Motion

- [x] 2.1 Add `ui/src/lib/brand.ts` with `brandMotion(view, progress)` and its tests (each view state, indexing on and off, no view); verify with `pnpm test`.
- [x] 2.2 Rebuild `BrandLockup.svelte` from separate parts (bars, step, squares, flush blocks) with a `motion` prop, Boot on mount that holds other motions until it ends, the keyframes for Boot, Index, Scan, Flush and Done, and the reduced-motion rules; keep the accessible name, `currentColor` and `pointer-events: none`.
- [x] 2.3 Pass the motion from `App.svelte` through `Topbar.svelte`; extend the tests: the rest pose draws the static file's mark, the motion class follows the prop, Boot defers a motion, the name stays `flushr`, no fill other than `currentColor`; verify with `pnpm test`.
- [x] 2.4 Check each motion in the running UI (demo in the browser at 1x and 2x, both themes, reduced motion on and off), and that the Flush bar shows no seam.

## 3. Docs

- [x] 3.1 Add a Motion part to DESIGN.md §9 Brand (the five motions, the four pixels as one group, when each plays, reduced motion, no lime) and update the `app-identity` mention of the still lockup where needed.

## 4. Integration

- [x] 4.1 Run `pwsh scripts/ci.ps1` and verify it is green.
