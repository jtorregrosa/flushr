# flushr — "Sluice" design system

> A sluice controls what goes out and how much. flushr doesn't "clean": it **measures, shows you the receipt, and lets go**.

All product copy, design files and docs are in **English**.

## 1. Principles

1. **The number leads.** The first thing the user sees is how much _Flush_ will reclaim, large and exact. Everything else breaks that number down.
2. **Receipt, not tree.** No checkbox tree. Sources are listed as ticket lines with dot leaders (`Chrome · cache ........ 1.24 GiB`). Selecting a source adds it to the receipt.
3. **Scanning is free, deleting is explicit.** The scan (preview) runs automatically and fast (Rust, parallel). The app has one primary button: _Flush_. flushr cleans; it does not shred files or wipe free space (out of scope).
4. **Safe by default.** Anything that can break sessions or passwords starts off and carries a risk tag instead of a modal dialog.
5. **Instrument, not toy.** 1 px rules, near-square corners, no soft shadows, no gradients, no glassmorphism.
6. **Keyboard first.** Everything is reachable by keyboard: `Ctrl+K` opens the command palette, `Space` toggles, `Enter` opens detail, `Ctrl+Enter` flushes, `Shift+Ctrl+Enter` does a dry run.

## 2. Color

Two themes: **Paper** (light) and **Ink** (dark). Same semantic name, different value.

| Semantic token     | Paper            | Ink              | Use                                                                                   |
| ------------------ | ---------------- | ---------------- | ------------------------------------------------------------------------------------- |
| `bg/base`          | `#F2EFE6`        | `#121110`        | Window background                                                                     |
| `bg/raised`        | `#FAF8F2`        | `#1B1A17`        | Panels, receipt                                                                       |
| `bg/sunken`        | `#E7E2D5`        | `#0B0B0A`        | Inputs, bar tracks, notices                                                           |
| `line/hair`        | `#D3CCBC`        | `#38352F`        | 1 px rules, separators                                                                |
| `line/strong`      | `#191816`        | `#EDE9DE`        | Active borders, focus, selected segment                                               |
| `text/primary`     | `#191816`        | `#EDE9DE`        | Main text                                                                             |
| `text/secondary`   | `#686357`        | `#8E887A`        | Metadata, paths, placeholders                                                         |
| `text/inverse`     | `#F2EFE6`        | `#121110`        | Text on `line/strong`                                                                 |
| `accent/flush`     | `#C6F432`        | `#C6F432`        | Primary action, freed bytes                                                           |
| `accent/flush-ink` | `#191816`        | `#121110`        | Text on `accent/flush`                                                                |
| `risk/danger`      | `#BA3418`        | `#FF6A47`        | Data the user can't get back: saved passwords, form data; hold-to-flush; error status |
| `risk/on-danger`   | `#FAF8F2`        | `#121110`        | Text on `risk/danger`                                                                 |
| `risk/caution`     | `#855B00`        | `#E8B43A`        | Signs you out, loses state, limited effect; busy status                               |
| `state/ok`         | `#397146`        | `#6FB07E`        | Done; ready status                                                                    |
| `state/hover`      | `#191816` α 0.08 | `#EDE9DE` α 0.08 | Overlay on hovered controls                                                           |
| `state/pressed`    | `#191816` α 0.16 | `#EDE9DE` α 0.16 | Overlay on pressed controls                                                           |
| `state/focus`      | `#2B59C3`        | `#7AA2FF`        | 2 px keyboard focus ring, outside the control                                         |
| `overlay/scrim`    | `#191816` α 0.32 | `#000000` α 0.56 | Behind the command palette                                                            |

**Contrast:** every text token passes WCAG AA (≥ 4.5:1) on `bg/base`, `bg/raised` and `bg/sunken` in both themes. The Paper values of `text/secondary`, `risk/*` and `state/ok` were darkened for this; don't lighten them back.

**Category palette** (spill-bar segments, always in this order; lifted in Ink to keep contrast):

| Category       | Paper           | Ink       |
| -------------- | --------------- | --------- |
| `cat/browsers` | `#C8693D` clay  | `#C8693D` |
| `cat/system`   | `#5D7A8C` slate | `#6F8EA1` |
| `cat/apps`     | `#B8962A` ochre | `#C4A33A` |
| `cat/dev`      | `#6F8F4E` moss  | `#7FA05C` |
| `cat/media`    | `#8A5A7A` plum  | `#A06E90` |
| `cat/other`    | `#A39C8C` sand  | `#7A7466` |

**Lime rule:** `accent/flush` appears **at most twice per screen**. Clean and Flushing: only the Flush button. Done: only the highlighter behind the freed figure (the button becomes secondary). When the receipt holds a `risk/danger` source, the Flush button turns `risk/danger` and there is no lime on screen.

In Figma: collection `Theme` (modes Paper / Ink) and collection `Scale` (`space/*`, `radius/*`, `row/*`). Every paint on screens and components is bound to a variable; switching the root frame's mode switches the whole theme.

## 3. Typography

- **Archivo** (variable, `wght` and `wdth` axes): UI and headings. Large figures use Archivo at `wdth 62` (condensed) — flushr's most recognizable trait.
- **JetBrains Mono**: paths, sizes in lists, keyboard shortcuts, logs.
- Both are OFL, so they can be embedded in the Rust binary.
- Figures are always tabular (`tnum`).

| Style            | Family            | Size / Line    | Weight                         | Use                                                                                       |
| ---------------- | ----------------- | -------------- | ------------------------------ | ----------------------------------------------------------------------------------------- |
| `figure/xl`      | Archivo `wdth 62` | 120 / 104, −2% | Bold                           | Reclaimable figure                                                                        |
| `figure/m`       | Archivo `wdth 62` | 44 / 44, −1%   | SemiBold                       | Receipt totals, screen headline                                                           |
| `brand/wordmark` | Archivo `wdth 62` | 26 / 26, −1%   | Bold                           | The name in the brand lockups, outlined (§9); the top bar shows the lockup, not live text |
| `title`          | Archivo           | 20 / 26, −0.5% | SemiBold                       | Panel header, Flush label                                                                 |
| `label`          | Archivo           | 14 / 20        | Medium                         | Rows, buttons                                                                             |
| `body`           | Archivo           | 14 / 21        | Regular                        | Running text                                                                              |
| `caption`        | Archivo           | 12 / 16, +8%   | SemiBold, UPPERCASE            | Group headers, eyebrows                                                                   |
| `mono`           | JetBrains Mono    | 13 / 20        | Regular                        | Sizes, paths                                                                              |
| `mono/s`         | JetBrains Mono    | 12 / 16        | Medium, UPPERCASE in risk tags | Shortcuts, chips, status bar                                                              |

No text is smaller than 12 px.

## 4. Shape, space and motion

- **Radii:** `0` for panels and rules, `2` for controls, `999` only for the toggle. Nothing else.
- **Spacing (base 4):** `4 · 8 · 12 · 16 · 24 · 32 · 48 · 64`, plus `2` (spill-bar gaps, key hints), `20`, `40` and `56` (option indent). Every padding and gap is bound to a `space/*` variable.
- **Borders:** 1 px `line/hair`; active becomes `line/strong`. Keyboard focus is a 2 px `state/focus` ring outside the control (not lime: lime is reserved for the action).
- **Interaction states:** every control has Default, Hover (`state/hover` overlay), Pressed (`state/pressed` overlay), Focus (ring) and Disabled (40% opacity).
- **Targets:** at least 24×24 px (WCAG 2.2 AA); toggles get a 24×24 hit area beyond the 28×16 track. A click on a source row expands it; only its toggle switches it (option lines, which have nothing to expand, switch on click).
- **Shadows:** none. Elevation is `bg/raised` plus a rule.
- **Density:** standard row 40 px, compact 32 px.
- **Motion:** 120 ms `cubic-bezier(.2,0,0,1)` for state changes; the byte counter rolls (tabular digits) during a flush. No bounce. Respect `prefers-reduced-motion`.

## 5. Signature components

1. **Spill bar** — horizontal bar segmented by category, 12 px tall, segments separated by 2 px of `bg/base`. The selected part is solid; the unselected part is a 45° hatch in the same color (pattern fill). It is the app's only data visualization.
2. **Receipt line** — **one row per app or system source**, never one per option: `[toggle] Google Chrome  1 of 15 on ........ 1.24 GiB  ›`. The detail counts the options that are on against the cleaner's total (`1 of 15 on`, `15 of 15 on`, `0 of 15 on`); it never lists them, because a browser has 11–15 options and names would not fit. A source with a single option shows what it holds instead (`312 items`); the size is what those options will free (secondary when the row is off). Leaders in `line/hair`, size in `mono`, right-aligned. The row shows a risk tag only when a risky option is on. The chevron expands the row in place (chevron points down while open).
   **The row toggle is derived from its options; it has no state of its own.** It is on when at least one option is on, off when none is. There is no mixed state: the count in the detail (`1 of 15 on`) already says how much is on, so a half-filled checkbox would only repeat it. Turning the row on restores the options that were on last time; the first time, it turns on the safe defaults (options with no risk tag). Turning the row off turns every option off. Turning the last option off turns the row off. The same rule makes the receipt and the hero total honest: a row can never look selected while it frees 0 B.
   2b. **Option line** — the options inside an expanded row: 32 px, `bg/raised`, indented under the app name, own toggle, label, leader, risk tag (always visible here, so the risk is known before switching it on), size. Options come from the CleanerML options of that cleaner. Receipt line and option line are one component, `SourceLine`, with a `Level` variant (Source / Option).
3. **Receipt panel** — fixed right column with a zig-zag top edge (6 px) like a torn ticket. Before flushing it is a short receipt by category (never more than six lines), total in `figure/m`, full-width _Flush_ button. During and after a flush it prints line by line per source; the sealed receipt is the record of what was deleted. The source list already shows every source, so the panel never repeats it.
4. **Risk tag** — `mono/s` chip with a border in the risk color. The text says the actual consequence, per source: `SIGNS OUT` (cookies, sessions), `LOSES TABS` (session restore), `LOSES DOWNLOADS` (offline caches), `SLOW` (rebuilds take time), `IRREVERSIBLE` (passwords, form data). Level `danger` (risk/danger color) for passwords, chat logs, recordings, backups and quarantine; `caution` otherwise. A source with no real side effect gets no tag: clearing history is what the user asked for, not a risk. The curated table lives in `crates/flushr-core/src/catalog/catalog.toml`; `flushr catalog` prints it. Community sources from winapp2.ini are not reviewed: none of their options is on by default, and an option with an upstream warning is tagged `IRREVERSIBLE` (caution). Applications already covered by the shipped rules are not listed twice.
5. **Toggle** — 28×16 switch, `bg/sunken` track, active in `line/strong` (not lime: lime is reserved for the action).
6. **Key hint** — shortcut in `mono/s`, `line/hair` border, radius 2.
7. **Command palette** — `Ctrl+K`, actions and sources, fuzzy search.
8. **Hold-to-confirm** — friction proportional to risk, never a modal. Flush is a single click while the receipt holds only untagged or `caution` sources. If it includes a `risk/danger` source, the button becomes `Hold to flush` in `risk/danger` and must be held for 1.5 s; the fill advances while held and cancels on release. Keyboard: hold `Enter` or `Space`. With `prefers-reduced-motion` the fill is a stepped counter instead of an animation. Settings offers "Confirm by typing" for people who can't hold a key.
9. **Segmented control** — adjacent options with a 1 px `line/strong` rule; the active one is inverted (`line/strong` fill, `text/inverse`). For real multi-choice settings only (e.g. units, theme). Built as the `Segment` component.
10. **Highlighter** — on Done, the freed figure sits on an `accent/flush` band, like a marker on the ticket.
11. **Category breakdown** — under the receipt lines: category, 4 px meter in its color, subtotal in `mono`.
12. **Notice row** — `bg/sunken` strip with a risk tag, one sentence and an optional ghost action. Used for limitations the user can fix (e.g. a source that needs admin rights: the action is _Restart as administrator_, see ADR 0008). A _SKIPPED_ row for a source whose application is running follows the applications that run now: flushr checks again, without a scan, when its window gets the focus back and every 3 seconds while the view is ready, so closing the browser removes the row.

## 6. Screen architecture

flushr has one main view, **Clean**, plus Settings. There is no tab bar: Settings is a ghost button at the right of the top bar (`Ctrl ,`).

```
┌ Topbar: brand · · · · · · · · · · · · Ctrl+K · Settings ┐
├ Hero: ready-to-flush figure (figure/xl) + spill bar     ┤
├ Sources (receipt lines, grouped)    │ Receipt + Flush   ┤
└ Status bar: state · files · sources · time · Paper/Ink  ┘
```

1. **Clean** (home) — scans automatically on open; live results. The hero figure is what _Flush_ will delete (the selected total), never the theoretical maximum; the line below says how much more is available and stays out.
2. **Expanded row** — options of one app inline (see Option line). Only one row is expanded at a time. A side panel (not modal) opens from an option for what needs more room: sample files, or the cookie site picker.
3. **Flushing** — the source list is locked (dimmed, not interactive) and the status bar says so; the receipt prints line by line; rolling counter; cancellable with `Esc`.
4. **Done** — flushr rescans: flushed rows read `0 B`, group subtotals and the spill bar show only what is left. Sealed receipt, time, file count, what was left out. No scheduling: BleachBit has none, and flushr runs when you open it.
5. **Projects** — a second working view, entered from the _Projects_ row in Developer tools (the row has a chevron but opens a view instead of expanding; its detail reads `3 of 5 projects on`). It replaces the hero and the source list; the receipt, Flush and the status bar stay, so whatever is chosen here is on the receipt at once. _‹ Back_ at the start of its header, _Back_ in the top bar or `Esc` returns (an open project closes first). See _Projects view_ below.
6. **Settings** — one scrolling page with a section index on the left. Changes apply at once (no Save button); `Esc`, the _‹ Back_ button above the section index or the _Back_ ghost button in the top bar returns. Lime does not appear. See _Settings content_ below.

There is no first-run screen: the first launch opens the Clean view with its toggles, like every other launch (owner's decision, 2026-12-05). Cookies to keep are set in Settings.

### States of the Clean view

Designed in Figma (page Screens, one section per state, Paper and Ink); the transitions are on the Specs page (`Spec — Screen states and transitions`).

| State           | What changes                                                                                                                                                                                                                                                                                              | Status bar |
| --------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- |
| Scanning        | Hero figure, progress bar and status bar update live (about 12 times a second); the sentence says where the scan is (`Reading Firefox · Cache — 3,208 files so far.`) and the row being read shows the status bar's busy dot (6 px `risk/caution`) before its size; Flush disabled until the first result | Busy       |
| Empty           | Nothing to reclaim: hero reads `0 B`, the source list shows an empty message instead of rows, Flush disabled                                                                                                                                                                                              | Ready      |
| Command palette | `Ctrl+K` opens a palette over an `overlay/scrim`; `Esc` closes it                                                                                                                                                                                                                                         | unchanged  |
| Confirm risky   | Receipt holds a `risk/danger` source: Flush becomes _Hold to flush_ in `risk/danger`; while held, the fill advances and the label counts down (`Keep holding · 0.9 s`)                                                                                                                                    | unchanged  |
| Flushing        | Source list locked; receipt prints line by line; `Esc` cancels (`Esc to cancel · can't be undone`)                                                                                                                                                                                                        | Busy       |
| Done            | Sealed receipt (`Freed`), highlighter on the freed figure, rescan                                                                                                                                                                                                                                         | Ready      |
| Error           | Some sources failed (e.g. a locked file): they are listed as skipped with the reason and a _Retry_ action; the rest is reported as freed                                                                                                                                                                  | Error      |

The status bar has three variants (`Ready` = `state/ok` dot, `Busy` = `risk/caution`, `Error` = `risk/danger`).

**Unselected rows are not disabled.** An unselected row keeps full-contrast text; only its size is secondary (it is not counted). The toggle and the hatched spill-bar segment carry the state.

### Projects view

Designed in Figma (page Screens, section _Projects_, Paper and Ink). Build output and dependency folders inside the owner's projects (`node_modules`, `target`, `bin`/`obj`, `.venv`, …) are found by the project scan and chosen one by one:

- **Header** like the hero: eyebrow `PROJECTS` with `5 projects · Esc goes back`, the figure is what the receipt takes from projects, and the sentence says how many projects are idle and how much stays out (`3 of 5 projects are idle for more than 30 days. 11.0 GiB more stays out until you add it.`).
- **Controls**: `LOOK IN` with `All fixed drives` (or the chosen folders, each removable), a secondary _Add folder_ button, and _Idle for more than_ with a select (7 to 365 days, default 30; setting `cleaning.project_idle_days`).
- **Kind chips**: one per artifact kind (an option of the Projects source), pressed when selected, with the size found. They are the source's option toggles, saved like any other selection.
- **List**: projects grouped by folder (the search root, or a drive's top-level folder such as `C:\Repositories`), largest first. A project row has the receipt toggle, name, detail (`Java · JavaScript · idle 94 days` or `changed today`), consequence tag and size; `Enter` or a click opens its artifact lines (path relative to the project, tag, size). An artifact whose kind is off is dimmed.
- **What is chosen**: an artifact is on the receipt when its kind is selected and, unless switched by hand, its project has not changed for more than the idle days. Hand switches last until flushr closes. A project's toggle switches all its artifacts.
- **Status bar**: `Ready · 5 projects · 3 idle · Space toggles · Esc goes back`.

### Cookies to keep

flushr's only exclusion list. It lets the user clear cookies without being signed out of the sites they use. Verified against the fork (`bleachbit/Cookie.py`, `Action.py`):

- **One list of domains for every browser** that has a cookie cleaner (Chromium-based and Firefox databases; Safari on macOS). Not one list per browser.
- **A domain covers its subdomains:** keeping `google.com` keeps `mail.google.com`.
- **The picker suggests real hosts:** it lists the distinct cookie hosts found across all browsers, so the user picks instead of typing.
- **Fail safe:** if the list can't be read, cookies are not cleaned at all and the row reports an error. Other options of that browser still run.

Where it shows up:

- The Cookies row says how many sites are kept (`Cookies · 3 sites kept`). The `SIGNS OUT` tag stays: every other site still signs out.
- Source detail for a Cookies row shows the kept sites and lets the user add or remove them in place.
- Settings → _Cookies to keep_ holds the full list.

Protected paths and languages to keep from BleachBit are not inherited.

### Settings content

Every entry maps to a BleachBit preference (`bleachbit/GuiPreferences.py`, `Options.py`). Toggles for on/off, segmented controls for real choices.

| Section          | Setting                                                       | Control     | BleachBit                                                                                                      |
| ---------------- | ------------------------------------------------------------- | ----------- | -------------------------------------------------------------------------------------------------------------- |
| General          | Theme: System / Paper / Ink                                   | segmented   | Dark mode (flushr adds "follow the system")                                                                    |
| General          | Size units: IEC / SI                                          | segmented   | `units_iec`. IEC (default) shows `KiB`/`MiB`/`GiB`, SI shows `kB`/`MB`/`GB`; the label always matches the math |
| General          | Language: Auto · English                                      | select      | Language (auto-detect)                                                                                         |
| General          | Remember window size and position                             | toggle, on  | Remember window geometry                                                                                       |
| Cleaning         | Show only installed apps                                      | toggle, on  | Hide irrelevant cleaners (`auto_hide`)                                                                         |
| Cleaning         | Close after flushing                                          | toggle, off | Exit after cleaning                                                                                            |
| Cleaning         | Confirm risky flushes: Hold 1.5 s / Type to confirm           | segmented   | Confirm before delete (flushr never uses a modal; see Hold-to-confirm)                                         |
| Cookies to keep  | Site list + _Add site_ (picker of real cookie hosts)          | list        | Cookie keep list                                                                                               |
| Custom locations | Path list + _Add folder_ / _Add file_                         | list        | Custom locations; they appear as _Custom_ in the System group, off by default                                  |
| Updates          | Check for updates                                             | toggle, on  | Check for updates                                                                                              |
| Updates          | Include beta releases                                         | toggle, off | Beta releases                                                                                                  |
| Updates          | Community cleaners (winapp2.ini, Windows only)                | toggle, off | winapp2.ini                                                                                                    |
| Advanced         | Debug log (description names the log folder; applies at once) | toggle, off | Debug messages                                                                                                 |

List rows (sites, paths) use the receipt grammar: mono value, leader, mono note, remove icon. Removing is reversible (re-add), so it needs no confirmation.

## 7. What we inherit and what we don't

**Inherit** (from BleachBit / the flushr fork): CleanerML definitions (108 cleaners) as the rule base, per-option warnings, cookies to keep (see §6), custom locations, CLI behavior. BleachBit's deep scan is split up: its developer options became the Projects source and its harmless name matches (`Thumbs.db`, `.DS_Store`, Office crash temporaries) the _Leftover files_ source in System; name-matched backups stay out (spike `docs/spikes/developer-cleaners.md` §5b).

**Beyond BleachBit** (each said explicitly in its change): developer tool caches (pnpm's store, Bun's cache and conda's package cache among them: a file they hard-link into projects counts only when all its links go, and once), Rust incremental caches as a Projects kind, uv's own cache prune (run as the signed-in user, unelevated; the gain is measured when it runs), the Android emulator's Quick Boot snapshots, the Projects source, and the _Docker engine_ source, which measures and prunes stopped Docker containers (first, so the images they held can go in the same flush), build cache, images and anonymous volumes through the Docker Engine API while Docker Desktop runs (ADR 0012). When Docker Desktop is stopped, its row is skipped with the usual _SKIPPED_ notice ("Docker engine is left alone: Docker Desktop is not running."). The _Virtual disks_ source compacts the disk files of WSL 2 and Docker Desktop through the Virtual Disk API. It checks each disk on its own: a disk a running distribution holds is left alone and the receipt lists it as skipped, while the disks of stopped distributions are compacted; Docker Desktop's disks are left alone while Docker Desktop runs. Its rows read `0 B` before the flush, because the gain is only known after compacting; the receipt and the done state report the measured gain.

**Don't inherit:** Expert mode (risky options rely on risk tags, safe defaults and hold-to-confirm, never on a global mode), file shredding, wipe free space, "overwrite files when cleaning", "Make chaff" (all out of scope: flushr reclaims space, it does not do secure deletion), protected paths (keep list), languages to keep, checkbox tree, separate Preview button, modal warning dialogs, GTK toolbar, plain-text log, tabbed preferences.

## 8. Figma file

| Page        | Contents                                                                                                                                                                                                                                                           |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Foundations | Brand (icon, small icon sizes, mark, lockups; §9), color swatches for both themes, typography specimens, spacing / radius / size scale — all bound to the variables and styles                                                                                     |
| Components  | Sections: Primitives (Toggle, KeyHint, RiskTag, CatSwatch, hatch tiles), Icons (+ IconButton), Actions & inputs (Button, Segment, Segmented, Select, CommandField), Lists & rows (SourceLine, GroupHeader, SettingRow, SideNavItem), App shell (Topbar, Statusbar) |
| Screens     | One section per state (Clean, Scanning, Empty, Command palette, Confirm risky, Flushing, Done, Error, Settings), each with a Paper and an Ink frame                                                                                                                |
| Specs       | `Spec — Row toggle` (derived app-row toggle) and `Spec — Screen states and transitions`                                                                                                                                                                            |

Every component has a description in Figma (what it is, props, behaviour). Node ids and build notes: [FIGMA.md](FIGMA.md). Still to design: the option side panel (sample files, cookie site picker).

## 9. Brand

The mark is three square bars. The middle one is lime and pushed out to the right; its end steps down and breaks into pixel squares, as if space were leaving the stack. Sources live in [`brand/`](brand/); the app icons in `crates/flushr-app/icons/` are generated from them with `pwsh scripts/brand-icons.ps1`.

**Construction (12-unit grid, all corners square):**

| Part                                        | Geometry (x, y, w, h in units)                                              |
| ------------------------------------------- | --------------------------------------------------------------------------- |
| Top and bottom bars                         | `0, 0, 10, 3` and `0, 9, 10, 3`                                             |
| Lime bar with its step (one shape, no seam) | `2.5, 4.5` → `12.5, 4.5` → step 1 wide, 1.5 down → `13.5, 7.5` → `2.5, 7.5` |
| Pixel squares                               | `14.2, 4.5` (1.2), `14, 6.6` (0.9), `15.8, 5.6` (0.7)                       |

The mark is 16.5 × 12 units. **Icon:** the mark at 72% of the plate width, centred, on a `#191816` plate with an 18% corner radius; the outer bars become `#EDE9DE`. **Lockup:** the mark is as tall as the name's ascender (`l`, `h`), sits on the baseline, and the name starts 2 units after the last square. The name is `brand/wordmark` (Archivo `wdth 62` Bold, −10 units tracking) converted to outlines, so the files render without the font.

**Clear space:** one bar height (3 units) on every side. **Minimum sizes:** the icon at 16 px and the lockup at 19 px tall, both only through their pixel-fitted files; the geometric files from 48 px (icon) and 32 px (lockup) up.

| File                                                                                                             | Where                                                                                                                                                                                                                                                         |
| ---------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`brand/icon.svg`](brand/icon.svg)                                                                               | App icon from 48 px up (exe, installer, taskbar at high DPI), store and release pages                                                                                                                                                                         |
| [`brand/icon-16.svg`](brand/icon-16.svg), [`icon-24.svg`](brand/icon-24.svg), [`icon-32.svg`](brand/icon-32.svg) | The 16, 24 and 32 px frames of `icon.ico`, drawn on the pixel grid                                                                                                                                                                                            |
| [`brand/mark.svg`](brand/mark.svg)                                                                               | The mark alone, on Paper                                                                                                                                                                                                                                      |
| [`brand/lockup-paper.svg`](brand/lockup-paper.svg), [`lockup-ink.svg`](brand/lockup-ink.svg)                     | README and docs, on light and dark                                                                                                                                                                                                                            |
| [`brand/lockup-mono.svg`](brand/lockup-mono.svg)                                                                 | One colour (`currentColor`), for print or a single-ink surface                                                                                                                                                                                                |
| [`brand/lockup-topbar.svg`](brand/lockup-topbar.svg)                                                             | The top bar: one colour, pixel-fitted (19 px tall), inlined by `BrandLockup.svelte` in `text/primary`. Here the name comes first and the mark follows it (the name at x 0, the mark at x 51, the same 3.4 px gap), so the pixels break off away from the name |

**Motion.** The top-bar lockup follows what the app is doing (`BrandLockup.svelte`, chosen by `brandMotion` in `ui/src/lib/brand.ts`). CSS keyframes on the inline SVG, `--motion-ease`, transforms and opacity only, one colour. The step and the three squares are **the four pixels**: in every motion they move with one pattern, staggered in that order, so the step never moves on its own.

| Motion | When                                                                       | What moves                                                                                                                                                                     |
| ------ | -------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Boot   | Once, when the window opens (1.35 s); a state that arrives meanwhile waits | The outer bars draw, the middle bar slides out, the four pixels break off in order, the name fades in                                                                          |
| Index  | While a scan indexes a volume (`Progress.indexing`)                        | Bars, then pixels, dim in a slow wave, top to bottom (1.8 s loop)                                                                                                              |
| Scan   | While any other part of a scan runs                                        | The four pixels leave the stack one after another in pixel steps and come back (1.6 s loop, 0.4 s apart)                                                                       |
| Flush  | While a flush runs                                                         | The pixels (outside in), then the middle bar in whole-pixel blocks (right to left), break off and shrink away; the bar regrows in one piece and the pixels return (2.6 s loop) |
| Done   | Once, when a flush finishes                                                | The pixels go, the middle bar steps back into three equal bars, then the mark returns to rest                                                                                  |
| Rest   | Otherwise                                                                  | Nothing: the static lockup                                                                                                                                                     |

The Flush blocks never sit side by side on their own (two anti-aliased edges leave a hairline): the solid bar stays under them and drops one block as that block leaves. There is no progress motion in the top bar; the hero and the status bar show progress. With `prefers-reduced-motion`, nothing moves: Boot and Done are skipped, and Index, Scan and Flush only fade the four pixels in turn.

**No lime inside the app.** The lime mark is for surfaces outside the window. In the top bar the lockup is one colour, so the lime rule (§2) keeps its meaning: lime means the action.

**Don't:** round the corners, recolour the lime bar, add gradients or shadows, stretch the mark, or set the name in live text as a logo.
