# scan-engine Specification

## Purpose
Resolves the loaded cleaner options to the concrete files, folders and registry entries they would affect on this machine and measures them, without changing anything, so flushr can show live totals and later build a deletion plan.

## Requirements

### Requirement: Scanning is read-only
A scan MUST NOT create, modify, delete, rename or lock any file, folder or registry entry. It SHALL only list directories, read metadata and open registry keys for reading.

#### Scenario: Scan leaves the tree untouched
- **GIVEN** a folder tree targeted by a `walk.all` option
- **WHEN** the option is scanned
- **THEN** every file and folder in the tree still exists with the same size and modification time

### Requirement: Cleaner variables expand to every combination
A path that references cleaner variables SHALL expand to one path per combination of the variables' values. A variable value with `search="glob"` SHALL contribute every existing path that matches the glob; a value with `search="winreg"` SHALL contribute the registry value it names, when present.

#### Scenario: Multi-value profile variable
- **GIVEN** variable `base` = `C:\B` and variable `profile` = `Default` plus glob `Profile *` matching `Profile 1` and `Profile 2`
- **WHEN** the path `$$base$$\$$profile$$\Cache` is expanded
- **THEN** it yields `C:\B\Default\Cache`, `C:\B\Profile 1\Cache` and `C:\B\Profile 2\Cache`

#### Scenario: Variable with no values
- **WHEN** a referenced variable has no value on this machine (for example its glob matches nothing)
- **THEN** the action yields no paths and no issue is reported

### Requirement: Environment variables resolve from this machine
Environment references SHALL resolve case-insensitively from the process environment. flushr SHALL also provide `%LocalAppDataLow%`, `%CommonAppData%`, `%Documents%`, the multi-value `%WindowsSystem%` (System32 and SysWOW64) and the multi-value built-in variables `$$ProgramFiles$$` and `$$CommonProgramFiles$$` (native and 32-bit folders).

#### Scenario: Case-insensitive lookup
- **GIVEN** the environment defines `LOCALAPPDATA=C:\Users\a\AppData\Local`
- **WHEN** the path `%LocalAppData%\Temp` is expanded
- **THEN** it yields `C:\Users\a\AppData\Local\Temp`

#### Scenario: Windows system folders
- **GIVEN** `WINDIR=C:\Windows` on 64-bit Windows
- **WHEN** the path `%WindowsSystem%\LogFiles` is expanded
- **THEN** it yields `C:\Windows\System32\LogFiles` and `C:\Windows\SysWOW64\LogFiles`

### Requirement: Unresolvable paths are never walked
When an environment variable is undefined, or an expanded path is not absolute, the scanner MUST skip that path and report a scan issue naming the cleaner, option and raw path. It MUST NOT interpret the unexpanded text as a path.

#### Scenario: Undefined environment variable
- **GIVEN** `%Foo%` is not defined
- **WHEN** an action with path `%Foo%\Cache` is scanned
- **THEN** no item is produced for that path and the report contains an issue for it

#### Scenario: Relative result
- **WHEN** a path expands to `Cache\data` (no drive or UNC prefix)
- **THEN** it is skipped and reported

### Requirement: Paths are normalized and deduplicated
Expanded paths SHALL use backslash separators. Within one option an item SHALL appear at most once, comparing paths case-insensitively.

#### Scenario: Two actions reach the same file
- **WHEN** two actions of one option resolve to `C:\x\a.log` and `c:/X/A.LOG`
- **THEN** the option lists the file once

### Requirement: File and glob searches
`search="file"` SHALL yield the path when it exists (files, folders and links alike). `search="glob"` SHALL yield every existing path matching the pattern, matching case-insensitively and including names that start with a dot.

#### Scenario: Missing file
- **WHEN** a `file` action points to a path that does not exist
- **THEN** the action yields nothing and no issue is reported

#### Scenario: Glob
- **GIVEN** a folder with `a.log`, `B.LOG` and `c.txt`
- **WHEN** a `glob` action with `*.log` is scanned
- **THEN** it yields `a.log` and `B.LOG`

### Requirement: Walk searches
For each folder the path (a glob) resolves to, `walk.files` SHALL yield every file below it; `walk.all` SHALL yield every file and folder below it; `walk.top` SHALL yield what `walk.all` yields followed by the folder itself. The starting folder MUST NOT be yielded except by `walk.top`. Every folder SHALL come after everything it contains.

#### Scenario: walk.all ordering
- **GIVEN** `T\a.txt`, `T\sub\b.txt`
- **WHEN** `walk.all` on `T` is scanned
- **THEN** it yields `T\a.txt`, `T\sub\b.txt` and `T\sub`, with `T\sub` after `T\sub\b.txt`, and not `T`

#### Scenario: walk.top includes the folder last
- **WHEN** `walk.top` on `T` is scanned
- **THEN** the last item is `T`

### Requirement: Links are never followed
The scanner MUST NOT descend into symbolic links or junctions. A link inside a walked folder SHALL be yielded as an item of its own with zero bytes; its target's contents MUST NOT be yielded.

#### Scenario: Junction inside a cache
- **GIVEN** `T\j` is a junction to `D:\Data` and `walk.all` on `T` is scanned
- **THEN** `T\j` is yielded and nothing under `D:\Data` is

### Requirement: Filters narrow the result
`regex` and `nregex` SHALL be tested against the item's file name and `wholeregex` and `nwholeregex` against its full path, case-insensitively, keeping items that match the positive and do not match the negative patterns. `type="f"` SHALL keep only files and `type="d"` only folders.

#### Scenario: Name filter
- **WHEN** a `walk.files` action with `regex="\.tmp$"` scans a folder with `a.tmp` and `b.dat`
- **THEN** only `a.tmp` is yielded

#### Scenario: Type filter
- **WHEN** a `glob` action with `type="d"` matches a file and a folder
- **THEN** only the folder is yielded

### Requirement: Exclusions remove items
An action's exclusions SHALL be expanded like action paths and matched case-insensitively. An exclusion without name patterns SHALL remove items whose path, or any parent folder of it, matches the exclusion path. An exclusion with name patterns SHALL remove files whose parent folder, or any folder above it, matches the exclusion path and whose file name matches one of the patterns.

#### Scenario: Excluded folder
- **GIVEN** an action walking `%LocalAppData%\App` with an exclusion `%LocalAppData%\App\Keep`
- **WHEN** the folder holds `a.tmp` and `Keep\b.tmp`
- **THEN** `a.tmp` is yielded and nothing under `Keep` is

#### Scenario: Excluded file pattern
- **GIVEN** an action walking `%LocalAppData%\App` with an exclusion `%LocalAppData%\App\*` limited to `*.db`
- **WHEN** the folder holds `x\a.db` and `x\a.tmp`
- **THEN** only `x\a.tmp` is yielded

### Requirement: Deep search only over chosen roots
`search="deep"` actions SHALL walk only the root folders the caller supplies for that scan, applying the action's filters. With no roots supplied they SHALL yield nothing. A scan SHALL walk each root once, however many deep actions it runs, and every deep action SHALL filter that one listing. Folders inside a deep root that a walk search of the same scan walks SHALL be listed once and shared by both. Results SHALL keep rule order. The presence check SHALL count a cleaner with a deep action as present without walking.

#### Scenario: Default scan
- **WHEN** a scan runs without deep-scan roots
- **THEN** options whose actions are all deep yield no items

#### Scenario: Root supplied
- **GIVEN** root `D:\Work` containing `x\Thumbs.db`
- **WHEN** a deep action with `regex="^Thumbs\.db$"` is scanned with that root
- **THEN** it yields `D:\Work\x\Thumbs.db`

#### Scenario: One walk for many deep actions
- **GIVEN** two deep options (`.tmp` and `.bak`) and one walk option between them
- **WHEN** they are scanned with one root
- **THEN** the root is listed once, each deep option yields its own files, and the report lists the options in rule order

#### Scenario: Walk inside a deep root
- **GIVEN** deep root `D:\Work` and a `walk.all` option on `D:\Work\Cache` containing `old.tmp`
- **WHEN** the walk option and a deep option matching `\.tmp$` are scanned together
- **THEN** `D:\Work\Cache` is listed once, and both options yield `D:\Work\Cache\old.tmp`

#### Scenario: Present before a scan
- **WHEN** the presence check meets a cleaner whose option has a deep action
- **THEN** the cleaner counts as present and nothing is walked

### Requirement: Registry actions report existing entries
A `winreg` action SHALL yield the registry key when it exists, or, when the action names a value, that value when it exists. Registry items SHALL count zero bytes. Keys under unsupported hives SHALL be reported as an issue.

#### Scenario: Missing key
- **WHEN** a `winreg` action names a key that does not exist
- **THEN** the action yields nothing and no issue is reported

### Requirement: Measurement per option
Each scanned option SHALL report its ordered items, the number of files and the reclaimable bytes. Only files removed by `delete` actions SHALL count toward reclaimable bytes, using their logical size. When the NTFS index lists a file with several hard links, the option SHALL count its bytes once, and only when all its links are among the option's items; otherwise the file counts 0 bytes in the option. For a project option, a linked file SHALL count toward its artifact only when all its links are in that artifact. A file whose links are all among the scan's items but held by several holders (options, or artifacts of a project option) SHALL be reported once in the report's shared links, grouped by the set of its holders with the group's file count and bytes. A link path listed by several options SHALL make every one of them a holder. Without the index, files count their logical size. Items of other supported commands SHALL be listed with zero reclaimable bytes. Options with unsupported commands SHALL be reported as unsupported.

#### Scenario: Delete action
- **GIVEN** `walk.files` on a folder with files of 10 and 20 bytes
- **WHEN** the option is scanned
- **THEN** it reports 2 files and 30 reclaimable bytes

#### Scenario: Vacuum action
- **WHEN** an option's only action is `sqlite.vacuum` on an existing 4096-byte database
- **THEN** the database is listed and the option reports 0 reclaimable bytes

#### Scenario: Hard links all in the option
- **GIVEN** the index lists `store\a` and `store\b`, two links of one 100-byte file, and nothing else links it
- **WHEN** an option deleting `store` is scanned
- **THEN** it reports 2 files and 100 reclaimable bytes

#### Scenario: A project still links the file
- **GIVEN** the index lists `store\a`, a 100-byte file also linked from `project\node_modules\a`
- **WHEN** an option deleting `store` is scanned
- **THEN** `store\a` is listed and the option reports 0 reclaimable bytes

#### Scenario: Links spread over two options
- **GIVEN** the index lists `store\a`, a 100-byte file also linked from `project\node_modules\a`, and nothing else links it
- **WHEN** an option deleting `store` and a project option whose artifact is `project\node_modules` are scanned
- **THEN** each option reports 0 bytes for the file, and the report has one shared group with both holders, 1 file and 100 bytes

#### Scenario: Links inside one artifact
- **GIVEN** `project\node_modules\a` and `project\node_modules\b` are the only two links of a 100-byte file
- **WHEN** the project option is scanned
- **THEN** the artifact and the option both count 100 bytes for the file

### Requirement: Unreadable entries do not stop the scan
When a folder cannot be listed or an entry's metadata cannot be read, the scanner SHALL skip that entry, record a scan issue with the path and the error, and continue with the rest of the scan.

#### Scenario: Access denied
- **GIVEN** a subfolder the user cannot list inside a walked folder
- **WHEN** the option is scanned
- **THEN** the other items are reported and the report contains an issue for the subfolder

### Requirement: Progress streams per option
While scanning, the scanner SHALL emit an event when each option starts and when it finishes, the latter carrying the option's file count and reclaimable bytes, followed by one final event when the scan ends. While an option collects items, the scanner SHALL also emit in-progress events with the option's counts so far, at most one every 100 ms per option. The presence check SHALL emit no events.

#### Scenario: Event order
- **WHEN** a scan of three options completes
- **THEN** each option's finished event follows its started event, any in-progress events of an option come between the two, and the final event comes last

#### Scenario: Long walk reports while it runs
- **WHEN** an option walks a folder with 50,000 files for more than 100 ms
- **THEN** at least one in-progress event for that option arrives before its finished event, with counts no greater than the finished ones

### Requirement: Scans can be cancelled
A scan SHALL stop promptly after cancellation is requested, without waiting for remaining options or folders, and SHALL report itself as cancelled. Options finished before cancellation keep their results.

#### Scenario: Cancel during a large walk
- **WHEN** cancellation is requested while a folder with 100,000 files is being walked
- **THEN** the scan returns within 200 ms, marked cancelled

### Requirement: Scan a subset of options
A scan SHALL cover every loaded option by default, or only the cleaners and options the caller selects.

#### Scenario: One cleaner
- **WHEN** the caller selects cleaner `google_chrome`
- **THEN** the report contains only options of `google_chrome`

### Requirement: Command-line scan
`flushr scan` SHALL scan this machine and print, per option with items, the cleaner and option ids, file count and reclaimable size, followed by the total and any issues. The total SHALL include every shared link group. For a project option it SHALL print each artifact on its own indented line with its path and size. `--json` SHALL print the same data as JSON, project options adding an `artifacts` list and the report a `shared` list when it has shared links, `--cleaner <id>` (repeatable) SHALL limit the scan and `--timings` SHALL print to standard error the elapsed time and the 15 slowest options with their times. It SHALL exit 0 on success.

#### Scenario: JSON output
- **WHEN** `flushr scan --json --cleaner windows_explorer` runs
- **THEN** the output is a JSON object with an `options` list, a `total` and an `issues` list, and the exit code is 0

#### Scenario: Timings
- **WHEN** `flushr scan --timings` runs
- **THEN** standard error shows the total time followed by up to 15 `cleaner/option` lines, slowest first

#### Scenario: Artifacts in JSON
- **WHEN** `flushr scan --json --cleaner projects` finds a `node_modules`
- **THEN** its option has an `artifacts` list whose entries carry `path`, `project`, `files`, `bytes` and `lastActivity`

### Requirement: Detection gates options
An option with detection entries SHALL be scanned only when at least one of them matches. A registry detection matches when its key exists. A path detection matches when its expanded pattern matches at least one existing file or folder. An option that is not detected SHALL yield no items and no issues. Options without detection entries SHALL be scanned as before.

#### Scenario: Application not installed
- **GIVEN** an option detected by `HKCU\Software\App` that does not exist
- **WHEN** it is scanned and its paths exist
- **THEN** it yields no items

#### Scenario: Detected by file
- **GIVEN** an option detected by `%LocalAppData%\App*` and a folder `%LocalAppData%\App2` exists
- **WHEN** it is scanned
- **THEN** its actions are scanned

### Requirement: One NTFS index per volume and scan
When the scanner is given access to NTFS volumes, it SHALL read the file records of every NTFS volume holding a walk root or a deep root once per scan, before walking, and walk and deep searches SHALL list folders on that volume from the index. File and glob searches SHALL NOT use it. The index SHALL NOT outlive the scan. The scanner SHALL send an event when it starts indexing each volume and another when that volume is done. Options that walk no folder and are not deep SHALL scan while the index builds instead of waiting for it.

#### Scenario: Not elevated
- **WHEN** the volumes cannot be read (an unelevated process)
- **THEN** the scan walks every folder and reports no issue for it

#### Scenario: Options that walk nothing start at once
- **GIVEN** an option that only deletes files found by a glob, and an option that walks a folder on an indexed volume
- **WHEN** the scan runs
- **THEN** the glob option starts before the volume is indexed and the walk option starts after it

### Requirement: Index listings match the walk
A folder listed from the index SHALL yield the items the folder walk yields: links listed with zero bytes and never descended, folders after their contents, claimed folders skipped, and file sizes equal to the logical size of the unnamed data stream. Folders SHALL be found through their long or short (8.3) names.

#### Scenario: Same items as the walk
- **GIVEN** an indexed volume holding `T\a.txt` (10 bytes), `T\sub\b.txt` (20 bytes) and a junction `T\j`
- **WHEN** `walk.all` on `T` is scanned
- **THEN** it yields `T\a.txt` with 10 bytes, `T\sub\b.txt` with 20 bytes, `T\sub` after `T\sub\b.txt`, and `T\j` as a link with zero bytes, and nothing below `T\j`

#### Scenario: Short path names
- **GIVEN** `TEMP` is `C:\Users\JTORR~1\AppData\Local\Temp` and `C:` is indexed
- **WHEN** a walk on `%Temp%` is scanned
- **THEN** the folder is found through its short name and listed from the index under that path

### Requirement: Folders the index cannot place are walked
A folder SHALL be walked from the file system when its volume has no index, when a component of its path is a link or is not in the index, or when the index failed to build.

#### Scenario: Folder outside the index
- **GIVEN** an index of `C:` only
- **WHEN** a walk on `D:\Cache` is scanned
- **THEN** `D:\Cache` is walked from the file system

### Requirement: Command-line scan timings include volume indexes
`flushr scan --timings` SHALL also print, for each volume the scan needed, how long its index took to build and how many entries it holds, or why the volume was walked instead. `flushr scan --walk` SHALL walk every folder without building indexes.

#### Scenario: Timings
- **WHEN** `flushr scan --timings` runs elevated on a machine whose profile is on NTFS volume `C:`
- **THEN** standard error shows a line for `C:` with the build time and entry count

### Requirement: Rules resolve against the signed-in user
When the account signed in to the app's Windows session differs from the account the process runs as, environment references SHALL resolve against the signed-in user's profile: `%UserProfile%`, `%AppData%`, `%LocalAppData%`, `%LocalAppDataLow%`, `%Temp%`, `%Tmp%`, `%Documents%`, `%UserName%`, `%HomeDrive%` and `%HomePath%`. Registry keys under `HKCU` SHALL be read from that user's hive. When both accounts are the same, or the signed-in user's profile cannot be read, the process environment SHALL be used unchanged.

#### Scenario: Another account approved the prompt
- **GIVEN** user `ana` is signed in and administrator `admin` approved flushr's elevation prompt
- **WHEN** the path `%LocalAppData%\npm-cache` is expanded
- **THEN** it yields `ana`'s local app data folder, not `admin`'s

#### Scenario: Registry under the signed-in user
- **GIVEN** user `ana` is signed in and the process runs as `admin`
- **WHEN** a `winreg` action names `HKCU\Software\Demo`
- **THEN** the key is looked up in `ana`'s hive

#### Scenario: Same account
- **WHEN** the signed-in user is the account the process runs as
- **THEN** paths and `HKCU` resolve exactly as from the process environment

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
