# flush-engine Specification

## Purpose
Turn a scan report and a selection into a reviewable deletion plan, and carry it out safely: protected locations are never touched, every item is re-validated before acting, links are never followed, busy items and running applications are skipped, and the result feeds the receipt. A dry run uses the same plan and deletes nothing.

## Requirements

### Requirement: Plans come only from scan results
A deletion plan SHALL be built from a scan report and a selection of options, and SHALL contain only items that the report listed for the selected options. Unsupported options SHALL NOT be planned. An item listed by several selected options SHALL be planned once, under the first option in report order.

#### Scenario: Only selected options
- **WHEN** a report lists items for `demo/cache` and `demo/logs` and only `demo/cache` is selected
- **THEN** the plan contains the `demo/cache` items and nothing from `demo/logs`

#### Scenario: Shared item
- **WHEN** the same file is listed by `demo/cache` and `demo/all`, both selected
- **THEN** the plan lists it once, under `demo/cache`

### Requirement: Plans can be reviewed
A plan SHALL expose, per option, its items and reclaimable bytes, a total, the blocked sources with their reason, and the refused items with their reason, and SHALL be serializable so the UI and the command line can show it before anything is deleted.

#### Scenario: Plan totals
- **WHEN** a plan holds two options of 100 and 50 bytes
- **THEN** its total is 150 bytes

### Requirement: Protected locations are never touched
flushr SHALL refuse any item that is a protected location or lies within a protected location's depth, both when planning and immediately before acting. Protected locations SHALL include drive roots, the Windows folder, the user profile, program folders, user data folders (Documents, Desktop, Pictures, Music, Videos), cloud-sync folders, credential folders, and any `.git`, `.hg`, `.svn` or `.bzr` folder with its contents.

#### Scenario: Protected folder itself
- **WHEN** an item is `%LocalAppData%` itself
- **THEN** it is refused as protected and the folder is left in place

#### Scenario: Below a protected depth
- **WHEN** an item is `%LocalAppData%\Temp\a.tmp`
- **THEN** it is not refused

#### Scenario: Version-control data
- **WHEN** an item is `C:\work\app\.git\index`
- **THEN** it is refused as protected

### Requirement: Items are re-validated before acting
Immediately before acting on a file-system item, flushr SHALL check that it still exists, that it is still the kind the scan saw, that no folder on its path is a link or junction, and that it is not protected. A missing item SHALL be reported as gone, a changed one as changed, and neither SHALL be counted as freed.

#### Scenario: File already gone
- **WHEN** a planned file was removed after the scan
- **THEN** it is reported as skipped (gone) and adds 0 bytes

#### Scenario: Path through a junction
- **WHEN** a folder on a planned item's path has been replaced by a junction
- **THEN** the item is skipped and nothing behind the junction is deleted

### Requirement: Links are removed, never followed
A planned symbolic link or junction SHALL be removed as a link; its target and the target's contents SHALL be left untouched.

#### Scenario: Junction in a cache
- **WHEN** a planned junction points to a folder with files
- **THEN** the junction is removed and the target folder and its files still exist

### Requirement: Files and folders are removed safely
Files SHALL be deleted permanently, clearing the read-only attribute when needed. Folders SHALL be removed only when empty; a folder that still has contents SHALL be skipped as not empty. Freed bytes SHALL be measured from the file at deletion time. A file with several hard links SHALL count as freed only when its last link is deleted, once, also when its links are deleted in parallel.

#### Scenario: Read-only file
- **WHEN** a planned file has the read-only attribute
- **THEN** it is deleted and its size is counted as freed

#### Scenario: Folder with unplanned content
- **WHEN** a planned folder still contains a file the plan did not list
- **THEN** the folder and that file are kept and the folder is skipped as not empty

#### Scenario: Hard links deleted together
- **GIVEN** `store\a` and `store\b` are two links of one 40-byte file, and nothing else links it
- **WHEN** both are deleted, in parallel
- **THEN** 40 bytes are counted as freed, once

#### Scenario: A project keeps a link
- **GIVEN** `store\a` is a 100-byte file also linked from `project\a`
- **WHEN** `store\a` is deleted
- **THEN** 0 bytes are counted as freed and `project\a` keeps its content

### Requirement: Busy and denied items are reported
A file in use by another process SHALL be skipped as in use. An item that cannot be removed for lack of rights SHALL be reported as a failure that needs administrator rights. Other errors SHALL be reported with their message. None of them SHALL stop the flush.

#### Scenario: File held open
- **WHEN** a planned file is open without delete sharing in another process
- **THEN** it is skipped as in use and the next items are still processed

### Requirement: Registry entries are deleted precisely
A planned registry value SHALL be deleted on its own; a planned registry key SHALL be deleted with its subkeys. Keys with fewer than three path components (for example `HKCU\Software`) SHALL be refused as protected.

#### Scenario: Value only
- **WHEN** the plan holds the value `Last` of `HKCU\Software\Demo`
- **THEN** that value is deleted and the key and its other values remain

#### Scenario: Shallow key
- **WHEN** the plan holds the key `HKCU\Software`
- **THEN** it is refused as protected

### Requirement: SQLite databases are vacuumed in place
A `sqlite.vacuum` item SHALL be vacuumed only when the file starts with the SQLite header; the freed bytes SHALL be the size reduction. A database locked by another process SHALL be skipped as in use; a file that is not SQLite SHALL be skipped and left unchanged.

#### Scenario: Not a database
- **WHEN** a `sqlite.vacuum` item is a text file
- **THEN** it is skipped as not SQLite and its content is unchanged

### Requirement: Commands not yet available are skipped
Items whose operation is a modify command flushr does not implement SHALL be skipped as not available yet, without touching them. Implemented modify commands are `sqlite.vacuum`, `cookie`, the app-data commands (`json`, `ini`, `office_registrymodifications`, `chrome.*`, `mozilla.*`) and the native commands. Native items SHALL be skipped as not available when no native operations are supplied.

#### Scenario: Cookie command
- **WHEN** a selected option plans an item with the `cookie` command
- **THEN** the item is not skipped as not available; it follows the keep-list rules

#### Scenario: JSON command
- **WHEN** a selected option plans an item with the `json` command
- **THEN** the item is not skipped as not available; it follows the app-data editing rules

#### Scenario: Unknown modify command
- **WHEN** a plan contains an item whose modify command flushr does not implement
- **THEN** the item is skipped as not available and the file is unchanged

#### Scenario: Native command without operations
- **WHEN** a selected option plans a `flushr.clipboard` item and no native operations are supplied
- **THEN** the item is skipped as not available

### Requirement: Sources whose application is running are skipped
A source SHALL be blocked when any of its running detectors matches: a process with the given executable name (case-insensitive), owned by the current user when `same_user` is set, or an existing lock path. Blocked sources SHALL be reported with the detector that matched, SHALL NOT be touched, and the check SHALL be repeated when the flush starts. flushr SHALL NOT terminate processes.

#### Scenario: Browser open
- **WHEN** `chrome.exe` runs for the current user and `google_chrome` options are selected
- **THEN** the `google_chrome` source is blocked with `chrome.exe is running` and none of its items is deleted

### Requirement: Dry run uses the same plan
A dry run SHALL execute the same plan with the same checks and SHALL report what would be freed, deleted, skipped and refused, without changing the file system or the registry. A file with several hard links SHALL count, in a dry run, as it would in the flush: once, when the plan reaches its last link.

#### Scenario: Preview
- **WHEN** a plan is executed as a dry run
- **THEN** every planned file still exists afterwards and the reported bytes equal the bytes of the files that passed the checks

#### Scenario: Links over two options
- **GIVEN** `store\a` and `project\a` are the only links of a 40-byte file, in two selected options
- **WHEN** the plan is executed as a dry run
- **THEN** 40 bytes are reported once and both links still exist

### Requirement: Results feed the receipt
A flush SHALL report, per option, the bytes freed, the number of items deleted, and the skipped and failed items with their reasons, together with blocked sources, refused items, whether it was a dry run and whether it was cancelled.

#### Scenario: Mixed outcome
- **WHEN** an option deletes two files of 10 and 20 bytes and one file is in use
- **THEN** its result shows 30 bytes freed, 2 deleted and 1 skipped (in use)

### Requirement: Progress and cancellation
A flush SHALL emit an event when each option starts and finishes (with its freed bytes) and a final event. Cancelling SHALL stop before the next item within 200 ms; items already deleted SHALL be reported and the report SHALL say it was cancelled.

#### Scenario: Cancel mid-flush
- **WHEN** the flush is cancelled while an option of 10,000 files is in progress
- **THEN** it returns within 200 ms, reports the files deleted so far, and is marked cancelled

### Requirement: Elevation helpers
flushr SHALL be able to tell whether it runs elevated and to restart itself through the Windows `runas` verb passing only the fixed argument `--elevated-restart`, never paths or a selection.

#### Scenario: Restart arguments
- **WHEN** an elevated restart is requested
- **THEN** the same executable is launched with exactly `--elevated-restart` as its arguments

### Requirement: Command-line flush
`flushr flush` SHALL scan, plan the safe defaults of the sources that were found (or of the `--cleaner` sources), add any `--option cleaner/option`, and print the plan with `--dry-run` or execute it with `--yes`. Without either flag it SHALL delete nothing and exit with status 2. `--json` SHALL print the report as JSON. The exit status SHALL be 1 when any item failed.

#### Scenario: Safety flag missing
- **WHEN** the user runs `flushr flush` without `--dry-run` or `--yes`
- **THEN** nothing is deleted and the exit status is 2

#### Scenario: Dry run of one source
- **WHEN** the user runs `flushr flush --dry-run --cleaner windows_explorer --json`
- **THEN** a JSON report with `dryRun: true` is printed and nothing is deleted

### Requirement: Cookies fail safe when the keep list is unreadable
When the keep list given to the flush could not be read, every `cookie` item SHALL fail with a reason saying so and its file SHALL be unchanged, while other items still run.

#### Scenario: Unreadable keep list
- **WHEN** the keep list failed to load and a cookie item is flushed
- **THEN** the item fails as keep list unreadable and the database is unchanged

### Requirement: Cookies are deleted when nothing is kept
When the keep list is empty, a `cookie` item SHALL delete the cookie database together with its `-wal` and `-shm` files, and the freed bytes SHALL be their sizes.

#### Scenario: Empty keep list
- **WHEN** the keep list is empty and a cookie database with a `-wal` file is flushed
- **THEN** both files are deleted and the freed bytes are their sizes

### Requirement: Only cookies of hosts not kept are removed
When the keep list is not empty, a `cookie` item SHALL delete the rows of hosts that are not kept from the `cookies` table (`host_key`) or the `moz_cookies` table (`host`) and then vacuum the database; the freed bytes SHALL be the size reduction of the database and its `-wal` file.

#### Scenario: Kept host survives
- **WHEN** the list contains `github.com` and a Chromium database holds rows for `.github.com`, `api.github.com` and `ads.example`
- **THEN** only the `ads.example` rows are deleted

### Requirement: Unknown or locked cookie databases are left alone
When the keep list is not empty, a cookie item that is not an SQLite database or has neither cookie table SHALL be skipped as not a cookie database and left unchanged. A database locked by another process SHALL be skipped as in use.

#### Scenario: Unknown schema
- **WHEN** a cookie item is an SQLite database without a `cookies` or `moz_cookies` table and the keep list is not empty
- **THEN** it is skipped as not a cookie database and its content is unchanged

### Requirement: Cookie dry run estimates without writing
In a dry run a cookie item SHALL NOT be modified. With an empty or unreadable list it SHALL be reported like a real run without acting; otherwise the estimated bytes SHALL be the database size times the share of rows that would be deleted.

#### Scenario: Dry run with a keep list
- **WHEN** a dry run meets a database where 3 of 4 rows would be deleted
- **THEN** the database is unchanged and the estimate is three quarters of its size

### Requirement: Items of an option run in parallel
A flush SHALL delete the files and links of one option in parallel. Edit and row-cleaner items SHALL run one at a time in plan order, after the deletions planned before them. Folders SHALL be removed after every other item of the option, deepest first; folders of the same depth MAY be removed in parallel. Re-validation, link, protection and cancellation checks SHALL apply to every item as before, and the option's result SHALL list skipped and failed items in plan order.

#### Scenario: Large cache
- **WHEN** an option plans 20,000 files in 4,000 folders
- **THEN** every file and folder is removed, the folders after their contents, and the result counts 24,000 deleted

#### Scenario: Folder with unplanned content
- **WHEN** a planned folder still contains a file the plan did not list
- **THEN** the folder is skipped as not empty, whatever order its planned files were removed in

### Requirement: Flushes act on the signed-in user
A flush SHALL use the same user resolution as the scan: paths, `HKCU` registry deletions, running-application lock files, which processes count as the user's own for running detectors, and the protected user folders (Documents, Desktop, Music, Pictures, Videos) SHALL belong to the signed-in user when another account elevated the app.

#### Scenario: Protected folders of the signed-in user
- **GIVEN** user `ana` is signed in and the process runs as `admin`
- **WHEN** a plan contains an item inside `ana`'s Documents folder
- **THEN** the item is refused as protected

### Requirement: Only chosen project artifacts are flushed
A flush that includes options of the Projects source SHALL plan from a scan report narrowed to the chosen artifacts: the artifacts that are not chosen, and every item inside them, are left out of the report the engine receives, so the plan cannot reach them.

#### Scenario: Active project kept
- **WHEN** a flush runs with `projects/node_modules` on the receipt and only the idle project's `node_modules` chosen
- **THEN** the plan holds only items under the idle project's folder and the active project's folder is untouched

#### Scenario: Nothing chosen
- **WHEN** every artifact of a selected kind is switched off
- **THEN** that option is not on the receipt and the flush does not list it

#### Scenario: Command line
- **WHEN** `flushr flush` runs with a projects option (by default or with `--option`)
- **THEN** only the artifacts of projects idle for more than `cleaning.project_idle_days` are planned, as in the Projects view without hand switches

### Requirement: Native options of one source run in order
A flush SHALL run options in parallel, except the options of one source whose items are all native: those SHALL run one after another, in plan order, while other options keep running in parallel.

#### Scenario: Containers before images
- **WHEN** a plan holds `docker_engine/stopped_containers` and `docker_engine/unused_images`
- **THEN** the stopped containers are pruned before the image prune starts, and never at the same time
