## Why

The owner decided on 2026-12-05 that flushr opens straight on the source list with its toggles, without the three first-run questions (main browser, keep you signed in, show expert options). The questions put a form between the owner and the receipt, and every answer is already a setting: expert mode and cookies to keep live in Settings.

## What Changes

- **BREAKING** The first-run panel is gone. The Clean view always shows the source list; the hero never reads `First run`.
- The `general.first_run_done` setting is removed. Existing settings files that carry it still load: unknown keys are ignored.
- The `general.main_browser` setting and "the main browser is listed first in the Browsers group" are removed too: the first-run question was the only way to set it, and a setting with no control is dead configuration. Browsers keep the catalog order.
- `CleanView.firstRun` and the `FirstRunView` / `BrowserChoice` types leave the IPC bindings.
- Design docs (DESIGN.md, FIGMA.md) and the Figma file drop the First run screen.

## Capabilities

### Removed Capabilities
- `first-run`: the first-run questions.

## Impact

- `crates/flushr-settings`: `General` loses two fields.
- `crates/flushr-app`: view-model loses `first_run`; regenerated `ui/src/lib/bindings.ts`.
- `ui/`: `FirstRunPanel` and its tests, the e2e spec, demo `?demo=firstrun`, store actions, hero eyebrow.
- Docs: DESIGN.md, FIGMA.md, architecture.md, CLAUDE.md decision table; Figma First run frames.
