## Why

The project scan (#51) finds build output and dependency folders across the owner's projects, but the Clean view can only switch a whole kind on or off: every `node_modules` on the disk, including the one of the project open in the editor. Developers need to choose project by project, and by default only the projects they have stopped touching (#52).

## What Changes

- A **Projects view**, entered from the *Projects* row in Developer tools (drill-down, like Settings): projects grouped by folder, each with its artifacts, kind chips, the folders to look in and an idle threshold. The receipt, Flush and the status bar stay visible; `Esc` or *Back* returns.
- **Per-artifact choice**: an artifact is on the receipt when its kind is selected and, unless the owner switched it by hand, its project has been idle for more than `cleaning.project_idle_days` (default 30). Hand switches live in memory until flushr closes.
- The receipt, the Clean view totals and the flush use only the chosen artifacts: the scan report given to the flush engine is narrowed to them.
- New setting `cleaning.project_idle_days` (1–3650, default 30).
- The catalog may mark a tagged option as on by default (`default = true`): the project kinds whose only cost is a rebuild or a download are on by default, because the idle rule already keeps active projects out. Python virtual environments stay off.
- Not in BleachBit: BleachBit has no project view (its deep scan only matches names). This is the flushr feature agreed in the developer-cleaners spike (§5b) and recorded in CLAUDE.md.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `clean-view`: the Projects row opens its own view; project artifacts are chosen one by one and only the chosen ones count.
- `flush-engine`: a flush of the projects source deletes only the chosen artifacts.
- `settings`: `cleaning.project_idle_days`.
- `source-catalog`: catalog entries may turn a tagged option on by default.

## Impact

- `flushr-core` (catalog `default`), `flushr-settings` (idle days), `flushr-app` (new `projects` module, view, state, seven IPC commands), the UI (`ProjectsPage`, drill row, store, demo API, tests), DESIGN.md §6 and FIGMA.md (screens already in Figma: section `44:5023`).
- No change to the scan engine or to the deletion code: the flush engine receives a narrowed report and plans from it as before.
