# Tasks

## 1. Brand sources

- [x] 1.1 Keep the final SVGs in `docs/design/brand/` under stable names (`mark.svg`, `icon.svg`, `icon-16.svg`, `icon-24.svg`, `icon-32.svg`, `lockup-paper.svg`, `lockup-ink.svg`, `lockup-mono.svg`, `lockup-topbar.svg`) and remove the exploration page; verify each file opens as a valid SVG in the browser.
- [x] 1.2 Document the brand in DESIGN.md (new section: construction on the 12-unit grid, clear space, minimum sizes, which version goes where, no lime inside the app) and update the `brand/wordmark` row; verify the section links each SVG by path.

## 2. App icon

- [x] 2.1 Write `scripts/brand-icons.ps1` (large PNG files via `pnpm tauri icon`, hand-fitted 16/24/32 PNG files, PNG-frame `icon.ico` with 16/24/32/48/64/256, copy only the files `tauri.conf.json` lists plus `icon.png`, delete `source.png`); verify by running it and reading back the ICO's frame sizes.
- [x] 2.2 Regenerate `crates/flushr-app/icons/` with the script and verify the 16, 32 and 256 px frames visually.
- [x] 2.3 Note the script in CLAUDE.md's command table and verify `pnpm build` bundles the new icon (installer and exe show it).

## 3. Top bar

- [x] 3.1 Add `BrandLockup.svelte` (inline one-colour lockup, `currentColor`, `role="img"`, `aria-label="flushr"`, `pointer-events: none` on the SVG) and use it in `Topbar.svelte` inside the drag-region element; remove `.t-brand` if nothing else uses it.
- [x] 3.2 Extend `Topbar.test.ts`: the lockup has the accessible name `flushr`, contains no lime fill, and its wrapper carries `data-tauri-drag-region`; verify with `pnpm test`.
- [x] 3.3 Check the top bar in both themes in the running UI (Clean screen: the Flush button is the only lime) and verify dragging by the lockup moves the window.

## 4. Figma and README

- [x] 4.1 Add a `Brand` section to the Figma `Foundations` page from the SVGs, replacing `App icon` `30:3298`; swap the `Topbar` wordmark for the one-colour lockup bound to `text/primary`; check both themes with `get_screenshot`; record node ids in FIGMA.md.
- [x] 4.2 Show the lockup at the top of README.md with a `<picture>` that picks the Paper or Ink file by colour scheme; verify the paths resolve.

## 5. Integration

- [x] 5.1 Run `pwsh scripts/ci.ps1` and verify it is green.

## Workflow follow-up

- Open the PR, squash-merge it, archive the change and move its card to Done on the project board.
