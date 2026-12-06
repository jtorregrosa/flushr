## ADDED Requirements

### Requirement: Project artifacts are found by marker below the project roots
Project actions SHALL yield artifacts only below the scan's project roots, minus its skipped folders. A folder SHALL qualify when it sits at the action's `path` relative to a folder holding the action's `marker` and holds the action's `inside` entry. One pass SHALL serve every project action of a scan, through the NTFS index when it can place a root and folder reads otherwise. A qualifying folder MUST NOT be searched further, so the outermost artifact wins across the scanned project options. `.git`, `$Recycle.Bin`, `System Volume Information` and every other folder whose name starts with a dot and is not an artifact itself MUST NOT be searched. Links are never followed. With no roots, project actions yield nothing.

#### Scenario: Marker decides
- **GIVEN** a root holding `web\package.json`, `web\node_modules\a.js` and `notes\node_modules\b.txt`
- **WHEN** `projects` › `node_modules` is scanned
- **THEN** `web\node_modules` and its contents are yielded and nothing under `notes` is

#### Scenario: Outermost wins
- **GIVEN** `web\node_modules\pkg\node_modules\c.js` below a `web` folder with `package.json`
- **WHEN** `projects` › `node_modules` is scanned
- **THEN** one artifact, `web\node_modules`, is reported and it includes `c.js`

#### Scenario: Hidden tool folders are not searched
- **GIVEN** a root holding `.vscode\extensions\x\package.json` and `.vscode\extensions\x\node_modules\y.js`
- **WHEN** `projects` › `node_modules` is scanned
- **THEN** nothing is yielded

#### Scenario: Skipped folders
- **GIVEN** a skipped folder `AppData` below the root holding a project with `node_modules`
- **WHEN** the option is scanned
- **THEN** nothing is yielded

### Requirement: Each artifact is measured on its own
A project option SHALL list each artifact's contents and then the artifact folder itself as items, and SHALL report in `artifacts` one entry per artifact with its path, its project (the nearest folder above it holding `.git`, else the folder holding the marker), its files, its bytes and the project's last activity (the newest change time of the project's own files and of `.git\index`, in seconds since the Unix epoch, when known). Options without project actions report no artifacts.

#### Scenario: Monorepo packages group under the repository
- **GIVEN** a repository `web` (holding `.git`) with `node_modules` (123 bytes) and `packages\ui\node_modules` (7 bytes), each next to a `package.json`
- **WHEN** `projects` › `node_modules` is scanned
- **THEN** it reports two artifacts, both with project `web`, of 123 and 7 bytes, and the option's bytes are 130

### Requirement: Project roots default to fixed drives and the profile
Scans from the app and the command line SHALL search projects below `cleaning.project_roots` when it is not empty, with nothing skipped. When it is empty they SHALL search every fixed drive and the signed-in user's profile, skipping on each drive `Windows`, `Program Files`, `Program Files (x86)`, `ProgramData`, `$Recycle.Bin`, `System Volume Information`, `Recovery`, `PerfLogs` and `Users`, and in the profile `AppData`, `scoop`, the profile entries protected with all their contents, and the Desktop, Music, Pictures and Videos folders. `flushr scan` and `flushr flush` SHALL accept `--project-root <DIR>` (repeatable), which replaces the setting for that run.

#### Scenario: Automatic roots
- **GIVEN** fixed drives C and D, profile `C:\Users\ana` and `cleaning.project_roots = []`
- **WHEN** the project roots are resolved
- **THEN** the roots are `C:\`, `D:\` and `C:\Users\ana`, and `C:\Users`, `C:\Users\ana\AppData` and `C:\Users\ana\OneDrive` are skipped

#### Scenario: Roots from the command line
- **WHEN** `flushr scan --cleaner projects --project-root C:\Repositories` runs
- **THEN** only `C:\Repositories` is searched and each artifact is printed under its option with its size

## MODIFIED Requirements

### Requirement: Command-line scan
`flushr scan` SHALL scan this machine and print, per option with items, the cleaner and option ids, file count and reclaimable size, followed by the total and any issues. For a project option it SHALL print each artifact on its own indented line with its path and size. `--json` SHALL print the same data as JSON, project options adding an `artifacts` list, `--cleaner <id>` (repeatable) SHALL limit the scan and `--timings` SHALL print to standard error the elapsed time and the 15 slowest options with their times. It SHALL exit 0 on success.

#### Scenario: JSON output
- **WHEN** `flushr scan --json --cleaner windows_explorer` runs
- **THEN** the output is a JSON object with an `options` list, a `total` and an `issues` list, and the exit code is 0

#### Scenario: Timings
- **WHEN** `flushr scan --timings` runs
- **THEN** standard error shows the total time followed by up to 15 `cleaner/option` lines, slowest first

#### Scenario: Artifacts in JSON
- **WHEN** `flushr scan --json --cleaner projects` finds a `node_modules`
- **THEN** its option has an `artifacts` list whose entries carry `path`, `project`, `files`, `bytes` and `lastActivity`
