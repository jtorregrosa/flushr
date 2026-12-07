# Figma reference (figwright)

The design lives in the flushr Figma file and is edited through the **Figwright** MCP server (`.mcp.json`) with the Figwright plugin open in Figma. `ping` tells you whether the plugin is connected. `get_document` only returns the active page: call `navigate_to_page` first.

## Pages

| Page        | Id        | Contents                                                                                                                                                                                                                                                                                                                                                                                                                      |
| ----------- | --------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Foundations | `0:1`     | `Brand` `41:4950` (imported from `docs/design/brand/`: `icons` `41:4954` with icon 256/32/24/16 and the mark, `lockups` `41:4956` with Paper and an Ink-mode panel `41:5008`; the SVG files are the source, re-import after changing them; since 2026-12-07 the files put the name first, re-import pending), `Color — Paper` `12:7262`, `Color — Ink` `12:7362`, `Typography` `12:7462`, `Spacing, radius & sizes` `12:7514` |
| Components  | `2:49`    | Sections Primitives `12:7060`, Icons `12:7061`, Actions & inputs `12:7062`, Lists & rows `12:7063`, App shell `12:7064`                                                                                                                                                                                                                                                                                                       |
| Screens     | `2:50`    | One section per state (below)                                                                                                                                                                                                                                                                                                                                                                                                 |
| Specs       | `11:3610` | `Spec — Row toggle` `8:2769`, `Spec — Screen states and transitions` `12:7074`                                                                                                                                                                                                                                                                                                                                                |

## Variables

`Theme` collection `VariableCollectionId:2:7`, modes **Paper** `2:0`, **Ink** `2:1`. Values are in [DESIGN.md](DESIGN.md) §2.

| Token          | Id        | Token                    | Id              |
| -------------- | --------- | ------------------------ | --------------- |
| bg/base        | `2:8`     | accent/flush             | `2:16`          |
| bg/raised      | `2:9`     | accent/flush-ink         | `2:17`          |
| bg/sunken      | `2:10`    | risk/danger              | `2:18`          |
| line/hair      | `2:11`    | risk/caution             | `2:19`          |
| line/strong    | `2:12`    | state/ok                 | `2:20`          |
| text/primary   | `2:13`    | risk/on-danger           | `2:74`          |
| text/secondary | `2:14`    | cat/browsers … cat/other | `2:21` … `2:26` |
| text/inverse   | `2:15`    | state/hover              | `11:3066`       |
| overlay/scrim  | `12:5362` | state/pressed            | `11:3067`       |
|                |           | state/focus              | `11:3076`       |

`Scale` collection `VariableCollectionId:2:27` (single mode `Default` `2:2`): `space/4…64` `2:28–2:35`, `space/2` `11:2944`, `space/20` `11:2945`, `space/40` `11:2946`, `space/56` `11:2947`, `radius/none|control|pill` `2:36–2:38`, `row/standard|compact` `2:39–2:40`.

Variable ids are passed as `VariableID:<id>`. A colour variable's alpha replaces the paint opacity.

## Text styles

Style ids keep the trailing comma.

| Style          | Id                                                                                                        |
| -------------- | --------------------------------------------------------------------------------------------------------- |
| figure/xl      | `S:f18cd7655bb486a0c9d1b54831577859b5ee6db4,`                                                             |
| figure/m       | `S:d577b6e0dc411b0672cb728a3b2acd8aa534dc23,`                                                             |
| brand/wordmark | `S:83f3e9102f59c410fb5fda0e3fed95a9e8ccaa49,`                                                             |
| title          | `S:409bbdca34aa2ba37b9fc4ae0da625ac173be7b5,`                                                             |
| label          | `S:7152576d9280d144d17af835eebad6bb0089ddc1,`                                                             |
| body           | `S:21b6253e9d61b942bea8eaed9709e7fca49ec410,`                                                             |
| caption        | `S:ce27824188dab210ab1aa9728cfd172589d98dba,` (set `textCase: UPPER` per node with `set_text_properties`) |
| mono           | `S:9bdc3e4020c2690dd8c46b8948641b3472400c77,`                                                             |
| mono/s         | `S:1a92c977300bcbb1c3e0a92a839e1f5df8119991,`                                                             |

## Components

| Component       | Id                                                   | Variants / props                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| --------------- | ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Toggle set      | `2:71`                                               | `State` Off/On × `Interaction` Default/Focus/Disabled. Off `2:53`, On `2:55`. Knob 10×10 with a 3 px inset on every side (variants without an inside stroke use 3 px padding)                                                                                                                                                                                                                                                                                                                                                                                |
| KeyHint         | `2:57`                                               | `Keys#2:0`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| RiskTag set     | `2:72`                                               | Caution `2:59`, Danger `2:61`, Slow `2:63`; label child `2:60` / `2:62` / `2:64` (override per instance)                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| CatSwatch set   | `2:73`                                               | browsers `2:65` … other `2:70`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| Icons           |                                                      | chevron-right `2:75`, search `2:78`, check `2:82`, close `2:85`, plus `2:88`, folder `2:91`, drive `2:94`, lock `2:101`, sun-moon `2:104`, chevron-down `5:2075`                                                                                                                                                                                                                                                                                                                                                                                             |
| IconButton      | `11:2948`                                            | 24×24; `Icon#11:47` (instance swap, any icon)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| Button set      | `2:154`                                              | `Kind` Flush/Secondary/Danger/Ghost × `State` Default/Hover/Pressed/Focus/Disabled; `Label#11:42`. Defaults: Flush `2:108`, Secondary `2:112`, Danger `2:114`, Ghost `2:116`                                                                                                                                                                                                                                                                                                                                                                                 |
| Segment set     | `7:2119`                                             | `State` Active `7:2115` / Idle `7:2117`; `Label#7:39`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| Segmented set   | `11:3883`                                            | `Count` 3 `11:3876` / 2 `11:3882`; children are Segment instances                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| Select          | `11:3889`                                            | `Value#11:77`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| CommandField    | `11:3619`                                            | `Placeholder#11:64`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| SourceLine set  | `2:155`                                              | `Level` Source/Option × `Selected` On/Off; `Source#2:11`, `Detail#2:14`, `Size#2:17`, `Risk#2:5` (bool), `RiskKind#2:20` (swap: RiskTag), `Option#12:92`                                                                                                                                                                                                                                                                                                                                                                                                     |
| GroupHeader     | `2:144`                                              | `Category#2:23`, `Count#2:24`, `Subtotal#2:25`, `Swatch#2:26` (swap: CatSwatch)                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| SettingRow      | `11:3896`                                            | `Title#11:78`, `Description#11:79`, `Show description#11:80`, `Control#11:81` (swap: Toggle, Segmented, Select)                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| SideNavItem set | `11:4101`                                            | `State` Active/Idle; `Label#11:82`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| Topbar          | `11:3641`                                            | Also the window title bar (no native decorations). `lockup` `41:4613` (one flattened vector `41:4929`, fill bound to `text/primary`, from `lockup-topbar.svg`; no lime; still mark-first until it is re-imported from the name-first file, pending), CommandField, ghost Button `action` `11:3627` (override its label through `I<topbar>;11:3627`), `caption` `30:3307` with 46×48 `minimize` / `maximize` / `close` (10 px glyphs in `text/secondary`; close hover is `risk/danger` in code). Right padding 0 so the caption buttons touch the window edge |
| Statusbar set   | `11:3676`                                            | `Status` Ready `11:3653` / Busy `11:3654` / Error `11:3665`; `Message#11:65`, `Units#11:69`, `Theme#11:73`                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| Hatch tiles     | `2:157`, `2:160`, `2:163`, `2:166`, `2:169`, `2:172` | stripes bound to `cat/*`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |

Component sets have `clipsContent: false` and 16 px around their variants so focus rings aren't cut.

## Screens (page Screens)

Each section holds the Paper frame (left) and the Ink frame (right, Theme mode Ink set on the frame). Screens are 1280×800 except Settings (1280×1800, scrolls). Every screen is a vertical auto-layout frame: Topbar instance, body, Statusbar instance.

| State                                      | Section   | Paper     | Ink       |
| ------------------------------------------ | --------- | --------- | --------- |
| Clean                                      | `12:7065` | `2:177`   | `2:523`   |
| Scanning                                   | `12:7066` | `11:4126` | `12:5670` |
| Empty                                      | `12:7067` | `11:4414` | `12:5969` |
| Command palette                            | `12:7068` | `11:4990` | `12:6398` |
| Confirm risky                              | `12:7069` | `11:4702` | `12:6097` |
| Flushing                                   | `12:7070` | `2:865`   | `11:3077` |
| Done                                       | `12:7071` | `2:1181`  | `11:3337` |
| Error                                      | `12:7072` | `12:5396` | `12:6730` |
| Settings                                   | `12:7073` | `7:2120`  | `8:2572`  |
| Not scanned (idle, startup)                | `30:3688` | `30:3689` | `31:4297` |
| Projects (drill-down from Developer tools) | `44:5023` | `44:5024` | `45:5553` |

Projects reuses the hero text styles, `Select`, `Button` (secondary), `Segment` (kind chips), `GroupHeader` (with the `cat/dev` swatch) and `SourceLine`/option lines for projects and their artifacts; the receipt adds a `cat/dev` line. Lime appears only on Flush.

**Pending (built in code first, plugin not connected):** the _‹ Back_ button (Ghost style, `chevron-left` + `Back`, `t-label`, `text/secondary`) at the start of the Projects header (before the `PROJECTS` eyebrow) and above the `Settings` heading in the Settings index, in both themes. Add it as a component and instance it in `44:5024`, `45:5553`, `7:2120` and `8:2572` (change `visible-back`).

Not scanned is the Clean frame with installed sources only, sizes `—`, the hero `0 B` in `text/secondary`, an empty spill bar, no legend or category meters, and a full-width secondary **Scan** button (no lime) in the receipt.

## Build notes (things that bit us)

- **Condensed Archivo:** "Archivo ExtraCondensed" is not loadable. Use family `Archivo` with `variationSettings: { wdth: 62 }`.
- **Bound solid paints need a placeholder color:** `{ type: "SOLID", color: {r:0,g:0,b:0}, boundVariables: { color: "VariableID:…" } }`. Without `color` the plugin throws.
- **`create_component` with `fromNodeId` is not batchable.** Neither is `bind_component_property`: call it one node at a time.
- **Instance overrides** use composite ids: `I<instanceId>;<childIdInComponent>`; nested instances chain them.
- **`$N` references only replace a whole id argument.** `I$0;2:117` does not resolve; create the instances first, then override in a second batch.
- **Large batches time out and do not roll back.** Keep a batch to about four new texts and never run two batches at once.
- **Don't add a TEXT property to variant sets whose variants need different default text** (RiskTag): it forces one default onto all variants.
- **Auto-layout:** screens and rows are auto-layout; move children with `reparent_nodes` (index) and `set_layout_props`, not `set_position`. Text containers must `HUG`.
- **Large reads:** whole-page scans exceed the output limit. Scope to one screen.
- **Brand artwork keeps its own colours:** the imported icon and lockups use fixed hex (they are artwork, like an image); only the one-colour top-bar lockup is bound to a variable. `import_svg` reads `currentColor` as black, so import with a hex and bind afterwards.
- **Lime budget:** check every new screen against the lime rule in DESIGN.md before calling it done.
