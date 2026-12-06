## Context

The project scan reports, for every option of the `projects` source, the artifact folders it found (`OptionScan.artifacts`: path, project, files, bytes, last activity) and every file inside them as items. The Clean view and the flush work per option. The design of the Projects screen is in Figma (section `44:5023`, Paper `44:5024`, Ink `45:5553`).

## Goals / Non-Goals

**Goals:** choose project artifacts one by one; idle projects on by default; the receipt and the flush follow the choice exactly; the view is reachable and usable from the keyboard.

**Non-Goals:** saving hand switches across runs; a "Project folders" list in Settings (the Projects view has its own *Add folder*); new artifact kinds; changing how the scan finds projects.

## Decisions

1. **Selection = kind ∧ (override ∨ idle).** The kinds are the source's options, so the existing selection persistence, the derived row toggle and the catalog defaults keep working. On top, an artifact needs either a hand switch or an idle project. A project with unknown activity counts as active (it stays out until added): the conservative choice.
2. **Hand switches in memory, keyed by folder.** They survive rescans (after a flush the removed folders are simply gone) and are dropped when flushr closes. Saving them would need a stale-entry policy for folders that no longer exist; the idle rule already gives a good default every time. Revisit if owners ask.
3. **The flush gets a narrowed report.** `projects::effective` clones the report and, for projects options only, keeps the chosen artifacts and the items under them (ancestor lookup in a set, so it stays linear in the items). The flush engine is untouched and still plans only from scan results. The report is cloned only when a projects option is on the receipt.
4. **The Clean view counts chosen bytes.** For projects options the selected bytes and files come from the chosen artifacts; *available* still uses everything found, so "stays out" is honest. The Projects row's detail reads `N of M projects on` and `SourceView.drill` tells the UI to open the view instead of expanding.
5. **Grouping.** Projects are grouped under the deepest search root that holds them; under a drive root, by the drive's top-level folder (`C:\Repositories` rather than `C:\`), which matches the Figma design and keeps groups meaningful with the automatic roots.
6. **Catalog `default = true`.** Safe defaults turn tagged options off. The project kinds are tagged `SLOW` or `LOSES DOWNLOADS`, but in the Projects view the idle rule is the real guard, so the catalog may override the default for an option. Python virtual environments stay off: recreating one can need the original interpreter and extra steps.
7. **The command line follows the idle rule.** `flushr flush` selects the catalog defaults, which now include the project kinds; without the idle rule it would remove the build output of the project being worked on. The narrowing moved to `ScanReport::retain_artifacts` (flushr-scan) so the app and the CLI share it; the CLI keeps only idle projects' artifacts (it has no hand switches).
8. **IPC returns both views.** The Projects commands return `ProjectsPage { projects, view }` so the receipt updates in the same round trip; kind chips go through `set_project_kind` (the projects source's `set_option`). Changing the folders rescans like custom locations.

## Risks / Trade-offs

- A hand switch on a project made inactive later is kept for the session → acceptable; it resets on restart.
- Cloning a large report for a flush costs memory once per flush → only when projects are on the receipt.
- The demo API duplicates the rules in TypeScript (as it does for the Clean view) → covered by component and e2e tests on the same fixtures.
