## Context

`BrandLockup.svelte` inlines the pixel-fitted top-bar lockup (`docs/design/brand/lockup-topbar.svg`): 19 px of artwork in a 21-unit viewBox, `currentColor`, `shape-rendering: crispEdges` on the mark. The middle bar and its step are one path. The motions were explored in a throwaway page (CSS keyframes on inline SVG) and agreed with the owner, including two corrections: the step is one of the pixels and moves with the three squares, and the Flush bar must show no seams between its blocks.

The view state (`idle`, `scanning`, `empty`, `ready`, `flushing`, `done`, `error`) reaches the UI typed. Volume indexing only reaches it as text in `Progress.sentence` and `Progress.status`.

## Goals / Non-Goals

**Goals:**
- One component that draws the lockup still or in one of five motions, chosen by a prop.
- One pure function that picks the motion from the view, testable without the DOM.
- Pixel-crisp at 1x: every moving part has whole-pixel geometry.
- Reduced motion: no movement, only an opacity cue while busy.

**Non-Goals:**
- No determinate Progress motion in the top bar (the hero and the status bar already show progress).
- No lime, no animation library, no Figma prototype of the motion (Figma documents the still lockup; DESIGN.md documents the motion).
- No change to the app icon.

## Decisions

**CSS keyframes on the inline SVG, no GSAP or Lottie.** The motions are transforms and opacity on nine rectangles; CSS does that on the compositor, honours `prefers-reduced-motion` with one media query, and adds no dependency. GSAP ships under its own proprietary licence, not an open-source one, which sits badly with a GPL-3.0 app, and would add tens of kilobytes for what CSS already does.

**Parts.** The mark is drawn from separate rects: the outer bars `b1` and `b3`; the middle bar `b2` (4, 7, 17, 5) without the step; the step `s0` (21, 9, 2, 3) and the squares `s1`–`s3` (24, 7, 2), (24, 10, 1), (27, 9, 1); and five flush blocks `k0`–`k4` over the middle bar, 4, 3, 3, 3 and 4 px wide (whole pixels, not 17/5). At rest, the parts give the same pixels as the static file. The four pixels carry `--i: 0..3` and every motion staggers them by `--i` with one keyframe, so they always move as one group.

**Flush without seams.** Two touching blocks with anti-aliased edges leave a hairline in Chromium even when they overlap and are opaque (crisp edges did not remove it in the exploration). So the solid middle bar stays under the blocks, and it drops one block (a stepped `scaleX` to the remaining width) at the moment that block starts to leave; the bar then regrows in one piece and the blocks reappear under nothing visible. Flush runs as one 2.6 s loop with explicit keyframe times per part (no delays), written out in the component.

**Choosing the motion.** `brandMotion(view, progress)` in `ui/src/lib/brand.ts`: `flushing` → Flush; `done` → Done; `scanning` with `progress.indexing` → Index; `scanning` → Scan; anything else and no view yet → Rest. Boot is not a view state: the component plays it once on mount and holds any other motion until it ends (1.1 s), so a scan that starts at launch does not cut it.

**Restarting.** The SVG is keyed on the active motion (`{#key}`), so entering a state restarts its keyframes from the first frame; leaving a loop snaps to the next state's first frame. Done plays once (`forwards`) and its last frame is the rest pose.

**`Progress.indexing`.** A typed `Option<String>` with the volume being indexed, filled from `ScanCounts.indexing`. Reading the status text would tie the logo to English copy. Bindings are regenerated; the demo API sends `null`, and the demo scan reports indexing for its first steps so the motion can be seen in the browser.

**Reduced motion.** `@media (prefers-reduced-motion: reduce)` removes every animation and replaces Index, Scan and Flush with an opacity pulse of the four pixels in turn (2.4 s, `--i` × 0.15 s). Boot and Done become the still lockup.

## Risks / Trade-offs

- [A short state flickers the logo, such as a scan that ends in 100 ms] → acceptable; the motion is a cue, not progress. Boot absorbs the start-up burst.
- [Snapping out of a loop mid-cycle] → each loop's first frame is the rest pose, and states change seldom; a smooth hand-off would need JS timing for little gain.
- [Constant animation while scanning costs CPU] → nine small rects, transform and opacity only; WebView2 throttles a hidden or minimised window.
- [Static file and component drift] → the component's doc comment names `lockup-topbar.svg`, and a test checks that the rest pose has the static file's rects.
