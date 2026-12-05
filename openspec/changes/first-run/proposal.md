## Why

The first time flushr opens, it should be useful at once and still learn the three things only the owner knows: which browser they use most, whether to keep them signed in, and whether they want the expert options. Today the Clean view is the only start screen and those choices are buried in Settings (issue #13).

## What Changes

- Two new settings: `general.first_run_done` (false until the questions are answered or skipped) and `general.main_browser` (source id, empty for none).
- The Clean view model gains `firstRun`: the browsers the scan found, the chosen main browser and whether expert mode is on. It is absent once the first run is done.
- While `firstRun` is present the Clean view keeps the scan running and swaps the source list for three questions: *Which browser do you use most?* (select over the found browsers), *Keep you signed in?* (Yes opens the cookies-to-keep picker, No does nothing) and *Show expert options?* (toggle for expert mode), plus a *Continue* button that marks the first run as done. Answers apply at once.
- The main browser is listed first in the Browsers group of the Clean view.
- Figma: First run section with Paper and Ink frames (`30:2630`, `30:2968`).

Out of scope: a wizard with several pages, importing settings from other cleaners, and changing the main browser from the Settings page (it stays editable with `flushr settings set general.main_browser <id>`).

## Capabilities

### New Capabilities

- `first-run`: the first-run questions, their persistence and their effect on the Clean view.

### Modified Capabilities

- none (the Clean view gets one extra optional field; existing requirements are unchanged)

## Impact

- `flushr-settings`: two new keys.
- `flushr-app`: `CleanView.firstRun`, main browser ordering, bindings.
- `ui`: first-run panel, store actions, demo API (`?demo=firstrun`), Vitest and Playwright tests.
- docs: README, `docs/architecture.md`, `docs/design/{DESIGN,FIGMA}.md`.
