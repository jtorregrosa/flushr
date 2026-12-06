# Tasks

## 1. Rule model and loader

- [x] 1.1 Add `Search::Project` (`flushr.project`) and `ProjectMatch { marker, inside }` to the rule model; other rule sources set no project match.
- [x] 1.2 Validate project actions in the CleanerML loader (plain relative `path`, `marker` glob, plain `inside`) and test valid and rejected actions.

## 2. Discovery and measurement

- [x] 2.1 Look folders up in the NTFS index by path and list their children (`Indexes::locate`, `Indexes::children`).
- [x] 2.2 Discover artifacts in one parallel pass over the roots: markers, `inside`, outermost wins, never-searched names, dot-folders, skipped folders, nested roots; projects by repository; last activity.
- [x] 2.3 Scan project options: list each artifact as walk.top, measure it into `OptionScan.artifacts`, count project actions as present.

## 3. Roots and settings

- [x] 3.1 Add `cleaning.project_roots` with absolute-path validation.
- [x] 3.2 Enumerate fixed drives in the OS layer and resolve automatic roots and skips in `Session::project_roots`.
- [x] 3.3 Pass the roots to scans in the app and the CLI; add `--project-root` to `scan` and `flush`.

## 4. Rules and output

- [x] 4.1 Add `rules/projects.xml` and its catalog row; update the embedded count, the cleaner bound and the snapshot.
- [x] 4.2 Print artifacts in `flushr scan` text and JSON output.

## 5. Checks

- [x] 5.1 Add scan tests against temporary trees (markers, outermost wins, repositories, skipped folders, folders without a marker).
- [x] 5.2 Scan this machine read-only with `--project-root C:\Repositories` and with the automatic roots; check no installed tool shows up.
- [x] 5.3 Run `pwsh scripts/ci.ps1` and verify it is green.
