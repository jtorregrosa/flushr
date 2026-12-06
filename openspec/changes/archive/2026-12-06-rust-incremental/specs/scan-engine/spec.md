## MODIFIED Requirements

### Requirement: Project artifacts are found by marker below the project roots
Project actions SHALL yield artifacts only below the scan's project roots, minus its skipped folders. A folder SHALL qualify when it sits at the action's `path` relative to a folder holding the action's `marker` and holds the action's `inside` entry. One pass SHALL serve every project action of a scan, through the NTFS index when it can place a root and folder reads otherwise. A qualifying folder MUST NOT be searched further, so the outermost artifact wins within each name; a folder MAY qualify for several actions with different paths (`target` and `target\debug\incremental`), and each distinct artifact SHALL be yielded once. Scan totals SHALL count an artifact that lies inside another artifact only once. `.git`, `$Recycle.Bin`, `System Volume Information` and every other folder whose name starts with a dot and is not an artifact itself MUST NOT be searched. Links are never followed. With no roots, project actions yield nothing.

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

#### Scenario: Nested kinds
- **GIVEN** `rs\Cargo.toml` and `rs\target\debug\incremental\x.o` of 100 bytes, with 10 more bytes elsewhere in `target`
- **WHEN** `rust_target` and `rust_incremental` are scanned
- **THEN** `rs\target` (110 bytes) and `rs\target\debug\incremental` (100 bytes) are both reported and the scan total is 110 bytes
