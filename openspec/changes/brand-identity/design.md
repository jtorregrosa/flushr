# Design

## Context

- The app icon in `crates/flushr-app/icons/` was exported from the Figma frame `App icon` (`30:3298`) as `source.png` and run through `pnpm tauri icon`. The bundler reads the four files `tauri.conf.json` lists (`32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.ico`).
- `tauri icon` builds every size, `icon.ico` included, by scaling one source down. At 16–32 px that blurs a mark made of thin bars and small squares.
- The top bar renders the name as text with the `.t-brand` style (Archivo `wdth 62`, Bold, 26 px). The top bar is also the title bar: `data-tauri-drag-region` makes its empty parts drag the window.
- Lime rule (DESIGN.md §2): `accent/flush` at most twice per screen, and on Clean and Flushing only on the Flush button.

## Goals / Non-Goals

**Goals:**
- One set of SVG sources that everything else is generated from, so a later tweak of the mark is a source edit plus one command.
- Crisp small icons: the frames Windows uses most often (16, 24, 32) are drawn, not scaled.

**Non-Goals:**
- Keeping the generator that drew the SVGs. The SVGs are the hand-tuned sources from now on.
- A tray icon or an overlay badge.

## Decisions

### SVG sources in `docs/design/brand/`, glyphs outlined
The name in the lockups is Archivo `wdth 62` Bold turned into outlines, so the files render the same without the font installed (README on GitHub, installer, Figma import). Archivo is OFL; a logo built from outlined glyphs is artwork, not a modified font, so the OFL's font-naming rules do not apply.
*Alternative:* `<text>` with a font reference. Rejected: rendering would depend on the viewer having Archivo.

### Icon generator: `scripts/brand-icons.ps1`
1. `pnpm tauri icon docs/design/brand/icon.svg -o <temp>`: large PNG files from the full-size icon.
2. The same command with `-p 16`, `-p 24`, `-p 32` on the matching hand-fitted SVG: one PNG per small size.
3. Write `icon.ico` with PNG-compressed frames 16, 24, 32 (hand-fitted) and 48, 64, 256 (from the large icon). PNG frames are valid in ICO on every Windows version flushr supports (10 22H2+), and the script writes the ICO header itself, so no new dependency.
4. Copy into `crates/flushr-app/icons/` only the files `tauri.conf.json` lists, plus `icon.png`. `32x32.png` comes from the hand-fitted 32 px SVG.

`source.png` is deleted: the SVGs replace it.

`build.rs` adds `cargo:rerun-if-changed=icons`. tauri-build embeds `icon.ico` in the exe but does not watch it, so without this a regenerated icon left the previous one in the exe (found while verifying the build).

`tauri.conf.json` sets `bundle.windows.nsis.installerIcon` and `uninstallerIcon` to `icons/icon.ico`. Without them the setup file and the uninstaller keep the default NSIS icon, which the App icon requirement rules out (also found while verifying the build).
*Alternative:* plain `pnpm tauri icon icon.svg`. Rejected: it scales the small frames down (the blur this change exists to avoid).
*Alternative:* a Python or Node ICO library. Rejected: a new toolchain dependency for ~30 lines of binary header.

### Top bar lockup as an inline SVG component
`BrandLockup.svelte` inlines the pixel-fitted top-bar lockup with `fill="currentColor"`, so it takes `text/primary` from CSS and follows the theme without new tokens. It has `role="img"` and `aria-label="flushr"`. The SVG gets `pointer-events: none` so a press on it lands on the wrapping element, which carries `data-tauri-drag-region` (Tauri checks the attribute on the event target, not its ancestors). The bars use `shape-rendering: crispEdges`; the name keeps anti-aliasing.
*Alternative:* `<img src="lockup.svg">`. Rejected: an image cannot inherit `currentColor`, so it would need one file per theme.

### No lime in the app chrome
The lime version of the mark is for surfaces outside the app UI (icon, installer, README). Inside the window the lockup is one colour, so the lime rule keeps its meaning: lime means the action.

### README shows the lockup per GitHub theme
A `<picture>` with `prefers-color-scheme` sources picks the Paper or Ink lockup.

### Figma
The `Foundations` page gets a `Brand` section (mark, icon, small frames, lockups) imported from the SVGs; it replaces the `App icon` frame `30:3298`. The `Topbar` component's text wordmark becomes the one-colour lockup with its fill bound to `text/primary`. Node ids go to FIGMA.md.

## Risks / Trade-offs

- [The hand-fitted top-bar lockup is fitted at 100% display scale; at 125% or 150% its edges no longer fall on whole pixels] → The bars still use `crispEdges`; the step and squares are 1–2 px and stay legible. Draw scale-specific versions only if it looks wrong on a real 150% screen.
- [Some old tools read only BMP frames from an ICO] → Windows 10+, rc.exe/winres and NSIS all read PNG frames. The release workflow builds and installs with the new icon, which checks the whole path.
- [The dark plate barely stands out on the dark taskbar] → The light bars and the lime carry the icon on dark; the plate exists for the light taskbar.

## Migration Plan

Regenerate the icons, commit them with the sources. No data or settings change; rolling back is reverting the commit.
