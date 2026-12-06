# Proposal

## Why

flushr's app icon is still the first sketch (a receipt crossed by a lime band), and the top bar spells the name in plain text. Neither is a mark someone recognizes in the taskbar or ties to the app. The owner chose a mark in a design pass on 2026-12-05: three square bars, the middle one lime and pushed out to the right, its end stepping down and breaking into pixel squares, as if space were leaving the stack.

## What Changes

- Add the brand sources as SVG in `docs/design/brand/`: the mark, the app icon at full size, hand-fitted icon frames for 16, 24 and 32 px, the horizontal lockup (Paper, Ink and one-colour) and the pixel-fitted top-bar lockup.
- Add a script that regenerates `crates/flushr-app/icons/` from those sources. The Windows `icon.ico` takes its 16, 24 and 32 px frames from the hand-fitted SVGs instead of scaling the large icon down.
- Replace the app icon (executable, window, taskbar, installer, shortcuts) with the new one.
- The top bar shows the one-colour, pixel-fitted lockup in `text/primary` instead of the text `flushr`. It carries no lime, so the lime rule holds (the Flush button stays the only lime on the Clean screen).
- Document the brand in DESIGN.md (construction, clear space, minimum sizes, which version goes where) and in Figma (`Foundations`, replacing the `App icon` frame), with node ids in FIGMA.md.
- Show the lockup at the top of the README.

Out of scope: a website, installer artwork other than the icon (NSIS header and sidebar images), and a light-on-dark variant of the icon plate.

## Capabilities

### New Capabilities
- `app-identity`: how flushr identifies itself to the user: the app icon Windows shows, and the mark in the top bar.

### Modified Capabilities

(none)

## Impact

- `docs/design/brand/` (new SVG sources), `scripts/brand-icons.ps1` (new).
- `crates/flushr-app/icons/*` regenerated; `tauri.conf.json` icon list unchanged unless the generator adds files the bundler needs.
- `ui/src/lib/components/Topbar.svelte` and its test; `.t-brand` in `typography.css` may become unused.
- DESIGN.md, FIGMA.md, README.md; Figma file (`Foundations` page, `Topbar` component).
- No new runtime dependencies. The generator uses the Tauri CLI already in the workspace.
