## Context

The engine crates expose everything the Clean view needs: `Catalog` (sources, risks, defaults, `visible`), `SourceSelection` (derived row toggle), `Scanner` with progress events and cancellation, `ScanReport::present_cleaners`, `RunningApps`, `os::elevation`, and `flushr-settings` (settings, selections, recovery). `flushr-app` only hosts the window. The UI is Svelte 5 with tokens and type classes already in `ui/src/lib/styles`.

## Goals / Non-Goals

**Goals:** a testable view-model in Rust, a small typed IPC surface, a faithful Svelte implementation of Figma *Clean / Scanning / Empty* in Paper and Ink, keyboard use, tests at each layer.

**Non-Goals:** flushing and its screens (#10), Settings view (#11), command palette (#12), first run (#13).

## Decisions

### D1 View-model in Rust, rendering in Svelte
`flushr_app::view::build(&ViewInput) -> CleanView` is a pure function (no Tauri, no I/O). Sizes are formatted in Rust with `ByteSize::format(units)` so the UI never re-implements rounding; raw byte counts are also sent for proportions (spill bar, meters). Alternative — sending the catalog and report and computing in TypeScript — duplicates the selection rules and was rejected.

`CleanView { state: Scanning|Ready|Empty, units, theme, total: Size, totalFiles, sourceCount, leftOut: Size, categories: Vec<CategoryView{category, label, selected: Size, available: Size, sourceCount}>, sources: Vec<SourceView{id, label, category, on, detail, size: Size, risk: Option<RiskView>, options: Vec<OptionView{id, label, on, supported, size: Size, items, risk, admin}>}>, notices: Vec<Notice>, status: StatusView{kind: Ready|Busy|Error, message}, scannedMs, scannedAt }`, `Size { bytes: u64 (as f64/number in TS via specta-safe u32? see D6), text, value, unit }`. `value`/`unit` split the formatted text for the hero (`9.47` / `GiB`).

Source size = sum of selected options' bytes when on, else sum of all options' bytes (shown secondary). Detail = `N of M on` when M > 1, else `<items> items`. Row risk = most severe risk among selected options (danger > caution).

### D2 State and threading
`AppState { inner: Mutex<Inner> }` with `Inner { rules, catalog, settings, selections, report: Option<ScanReport>, scanning: Option<CancelToken>, elevated, blocked, progress }` managed by Tauri. `start_scan` sets `scanning`, spawns a `std::thread` that runs `Scanner::scan` with a crossbeam channel; a forwarding loop emits `ScanProgress` per `OptionFinished` and finally stores the report and emits `ViewChanged`. Cancelled scans keep the previous report. The rule set, catalog (shipped + stored community) and settings are loaded once at start-up; running apps are detected per scan.

### D3 Commands and events
Commands (all return `Result<_, String>` where fallible): `app_info`, `get_view -> CleanView`, `start_scan`, `cancel_scan`, `set_source(cleaner, on) -> CleanView`, `set_option(cleaner, option, on) -> CleanView`, `set_theme(theme) -> CleanView`, `restart_elevated` (calls `os::elevation::restart_elevated(current_exe)` then exits the app). Events: `ScanProgress { done, total, files, bytes, text }`, `ViewChanged(CleanView)`. A flush request (Ctrl+Enter) is a UI-only intent until #10.

### D4 Persistence
`set_source`/`set_option` save `selections.json` immediately via `flushr_settings::save_selections`; failures are logged with `tracing` and surfaced as status `Error` message, never block the UI. `set_theme` uses `update_settings("general.theme", …)`. Recovery notices from damaged files are logged.

### D5 UI structure
`src/lib/api/` — `Api` interface (`getView`, `startScan`, `cancelScan`, `setSource`, `setOption`, `setTheme`, `restartElevated`, `onProgress`, `onView`), `tauri.ts` (wraps generated bindings) and `demo.ts` (in-memory data mirroring the Figma Clean screen; applies the same selection rules in a simplified form). `main.ts` picks Tauri when `isTauri()`, otherwise demo. `src/lib/view.svelte.ts` holds `$state` for the view, progress and expanded row. Components in `src/lib/components/`: `Topbar`, `CommandField`, `Button`, `Hero`, `SpillBar`, `SourceList`, `GroupHeader`, `SourceLine`, `OptionLine`, `Toggle`, `RiskTag`, `KeyHint`, `Receipt`, `NoticeRow`, `Statusbar`. Styling uses CSS variables from `tokens.css` and `.t-*` classes; measurements come from Figma (topbar 48, rows 40/32, receipt column 360, statusbar 28).

### D6 Numbers over IPC
specta refuses `u64` by default (BigInt). Byte counts cross IPC as `f64` (exact up to 2^53 bytes = 8 PiB), files as `u32`-saturated `f64`. Alternatively enable specta BigInt export — rejected, the UI only needs proportions.

### D7 Keyboard and accessibility
The list is a `role="tree"`-like roving-tabindex container implemented as `role="list"` with buttons; one tab stop, ArrowUp/Down move across visible rows and option lines, Space toggles, Enter expands, Escape collapses. Toggles are `role="switch"` with `aria-checked` and `aria-label`. Global Ctrl+Enter / Shift+Ctrl+Enter dispatch a `flush-request` intent only when Flush is enabled.

### D8 Tests
Rust: unit tests for `view::build` (totals, categories, detail, row risk, hidden absent sources, notices, empty state, units) and selection command helpers on an in-memory state with fixture rules (no Tauri runtime). UI: vitest + @testing-library/svelte (jsdom) for SourceLine/Toggle/keyboard/Receipt; Playwright smoke test against `vite preview` in demo mode checking hero, a toggle changing the total, and expansion.

## Risks / Trade-offs

- Large lists (2,000+ community sources) may render slowly → keyed `{#each}`, only expanded row renders options; virtualisation later if needed.
- Demo api diverges from the real one → it implements the same `Api` interface and the Playwright test only checks layout behaviours.
- Playwright browser download adds CI time → only Chromium, only in the UI job.
