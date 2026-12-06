## 1. Catalog and settings

- [x] 1.1 Catalog entries accept `default = true` for an option; project kinds on by default except `python_venv`
- [x] 1.2 Setting `cleaning.project_idle_days` (default 30, 1–3650, checked on set and on load)

## 2. App backend

- [x] 2.1 `projects` module: choice rule, chosen sizes, narrowed report, Projects view model with groups, kinds and details
- [x] 2.2 Clean view counts only chosen artifacts; `drill` flag and `N of M projects on` detail on the Projects row
- [x] 2.3 State: in-memory hand switches, `set_project`, `set_artifact`, project folders (rescan), idle days, narrowed report for flushes
- [x] 2.4 IPC commands and regenerated bindings
- [x] 2.5 `ScanReport::retain_artifacts` shared with the CLI; `flushr flush` keeps only idle projects' artifacts

## 3. UI

- [x] 3.1 `ProjectsPage`: header, folders and idle select, kind chips, grouped project rows with artifact lines, keyboard (arrows, Space, Enter, Esc)
- [x] 3.2 Drill row in the source list, routing with the receipt kept, Back and Esc, palette entries, status bar
- [x] 3.3 Demo API with project fixtures; component and e2e tests

## 4. Docs

- [x] 4.1 DESIGN.md §6 Projects view; FIGMA.md screen ids
