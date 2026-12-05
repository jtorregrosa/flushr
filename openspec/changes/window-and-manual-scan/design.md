## Context

Owner feedback on 2026-12-05: borderless window with our own controls, no scan at startup, and a misaligned toggle knob.

## Decisions

- **Title bar = top bar.** No second strip: the existing 48 px `Topbar` gets `data-tauri-drag-region` on its empty parts and three 46×48 caption buttons at the right edge (Windows caption size). Glyphs are 10 px line icons in `text/secondary`; hover uses `state/hover`, close hover uses `risk/danger` with `risk/on-danger` glyph, the Windows convention for close. In a plain browser (demo, tests) the buttons are hidden.
- **Idle instead of an empty Scanning.** A view with no report and no running scan is `idle`. Only installed apps are listed, with their toggles, sizes `—` and single-option details *not scanned*, so the owner chooses what to measure before the first scan. *Installed* comes from a **presence check** that runs at startup in the background: `Scanner::present` walks each cleaner's actions and stops at the first item it finds, exactly BleachBit's `Cleaner.auto_hide()` (verified in `bleachbit/Cleaner.py`: the first command result un-hides the cleaner). It measures nothing and builds no plan, so it is not a scan; deep searches are skipped and options with a native command count as present (estimating them can be slow). Until it answers the list reads *Looking for installed apps…*. A rebuild of the sources before the first scan re-runs the check. After a scan the scan report decides, as before. Hero eyebrow `NOT SCANNED`, figure `0 B` in `text/secondary` (a dash renders as a heavy bar at figure size), sentence *Nothing measured yet. Scan to see what can go.*, status `Ready · not scanned`. The receipt shows a secondary **Scan** button (lime stays reserved for Flush). The palette entry reads *Scan* in Idle and *Scan again* otherwise.
- **Which scans stay automatic.** After a real flush (the receipt shows what is left) and after a Settings change that rebuilds the sources when a report already exists: both follow an explicit owner action and only refresh numbers already on screen. Before the first scan nothing starts on its own.
- **First run.** Without a report the browser question lists every browser source of the catalog (expert-only ones excluded unless Expert mode). After a scan it narrows to the installed ones, as before.
- **Toggle.** With `box-sizing: border-box`, a 28×16 track with 1 px border and 2 px padding leaves a 22×10 slot. The knob is now 10×10 and travels 12 px.

- **Row click opens, toggle switches.** DESIGN.md §2 gave the whole row to the toggle; the owner prefers a click to reveal the options and the toggle to be the only switch. The row stays the single focus target with `role=switch` (Space switches, Enter expands) so keyboard and screen readers keep working; the toggle catches the pointer with a 24×24 hit area (4 px beyond the track) and stops the click from reaching the row. Option lines keep switching on click: there is nothing to expand. DESIGN.md is updated.

## Risks

- Undecorated windows on Windows lose Snap Layouts on the maximize button hover. Accepted: Aero Snap by dragging and `Win+arrows` still work.
- Figma's Topbar component must gain the window controls so design and code match; done in the Figma file when figwright is connected, otherwise tracked as an issue.
