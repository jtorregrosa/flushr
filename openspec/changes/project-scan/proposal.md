## Why

Project build output and dependency folders are the largest reclaimable space on a developer's machine: on the owner's machine `node_modules`, Rust `target`, Maven, Gradle and .NET output and Python virtual environments hold about 128 GiB, far more than every tool cache together. BleachBit only reaches them through its name-matched deep scan, which the owner retired (spike `docs/spikes/developer-cleaners.md` §5b): a folder named `build` or `bin` is not safe to delete on its name alone. This change adds the engine half of issue #52: marker-checked discovery of project artifacts and the `projects` cleaner. The Projects view (per-project review and the idle-days rule) follows in `projects-view`. This is a feature BleachBit does not have.

## What Changes

- A flushr-only search, `search="flushr.project"`: `path` names the artifact relative to a project folder, `marker` (a name glob) must sit next to it, and `inside` (a plain name) must sit inside it. The loader rejects absolute paths, variables, wildcards in `path` or `inside`, and `.`/`..` steps.
- Discovery: one pass over the project roots serves every project action of a scan, through the NTFS index when it can place a root and folder reads otherwise. A qualifying folder is not searched further, so the outermost artifact wins. `.git`, the Recycle Bin, System Volume Information and other dot-folders that are not artifacts themselves are never searched.
- Each artifact is listed with its contents and then the folder itself, and measured on its own: `OptionScan.artifacts` gives its path, project (the repository holding it, else the marker folder), files, bytes and the project's last activity.
- Project roots: a new setting `cleaning.project_roots` (absolute folders). Empty, the default, means every fixed drive plus the user's profile, skipping system folders, `Users`, `AppData`, `scoop`, the profile folders whose contents are protected, and Desktop, Music, Pictures and Videos. The CLI takes `--project-root` on `scan` and `flush`.
- A new `projects` cleaner (Developer tools): Node.js dependencies, JavaScript build caches, Rust and Maven `target`, Gradle, .NET and Flutter build output, Python virtual environments and Python caches. Dependencies and environments are tagged `LOSES DOWNLOADS`, build output `SLOW`; Python caches are untagged.
- `flushr scan` prints each artifact under its option (text) and includes `artifacts` in JSON.

## Capabilities

### New Capabilities

### Modified Capabilities

- `cleaner-rules`: the `flushr.project` search and the shipped `projects` cleaner.
- `scan-engine`: project discovery, per-artifact measurement and project roots.
- `settings`: `cleaning.project_roots`.

## Impact

- `flushr-core` (rule model: `Search::Project`, `ProjectMatch`), `flushr-cleanerml` (validation, `rules/projects.xml`, counts, snapshot), `flushr-scan` (`projects.rs`, index lookups by folder, `ScanRequest.projects`, `OptionScan.artifacts`), `flushr-clean` (fixed-drive enumeration in the OS layer, `Session::project_roots`), `flushr-settings`, `flushr-app` and `flushr-cli` (roots passed to scans, CLI output).
- Catalog: one row for `projects`. No UI change yet; until `projects-view`, the source shows as an ordinary Developer tools row.
- No new dependency.
