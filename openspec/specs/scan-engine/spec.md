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

### Requirement: Deep search only over chosen roots
`search="deep"` actions SHALL walk only the root folders the caller supplies for that scan, applying the action's filters. With no roots supplied they SHALL yield nothing.

#### Scenario: Default scan
- **WHEN** a scan runs without deep-scan roots
- **THEN** options whose actions are all deep yield no items

#### Scenario: Root supplied
- **GIVEN** root `D:\Work` containing `x\Thumbs.db`
- **WHEN** a deep action with `regex="^Thumbs\.db$"` is scanned with that root
- **THEN** it yields `D:\Work\x\Thumbs.db`

### Requirement: Registry actions report existing entries
A `winreg` action SHALL yield the registry key when it exists, or, when the action names a value, that value when it exists. Registry items SHALL count zero bytes. Keys under unsupported hives SHALL be reported as an issue.

#### Scenario: Missing key
- **WHEN** a `winreg` action names a key that does not exist
- **THEN** the action yields nothing and no issue is reported

### Requirement: Measurement per option
Each scanned option SHALL report its ordered items, the number of files and the reclaimable bytes. Only files removed by `delete` actions SHALL count toward reclaimable bytes, using their logical size. Items of other supported commands SHALL be listed with zero reclaimable bytes. Options with unsupported commands SHALL be reported as unsupported.

#### Scenario: Delete action
- **GIVEN** `walk.files` on a folder with files of 10 and 20 bytes
- **WHEN** the option is scanned
- **THEN** it reports 2 files and 30 reclaimable bytes

#### Scenario: Vacuum action
- **WHEN** an option's only action is `sqlite.vacuum` on an existing 4096-byte database
- **THEN** the database is listed and the option reports 0 reclaimable bytes

### Requirement: Unreadable entries do not stop the scan
When a folder cannot be listed or an entry's metadata cannot be read, the scanner SHALL skip that entry, record a scan issue with the path and the error, and continue with the rest of the scan.

#### Scenario: Access denied
- **GIVEN** a subfolder the user cannot list inside a walked folder
- **WHEN** the option is scanned
- **THEN** the other items are reported and the report contains an issue for the subfolder

### Requirement: Progress streams per option
While scanning, the scanner SHALL emit an event when each option starts and when it finishes, the latter carrying the option's file count and reclaimable bytes, followed by one final event when the scan ends.

#### Scenario: Event order
- **WHEN** a scan of three options completes
- **THEN** each option's finished event follows its started event, and the final event comes last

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
`flushr scan` SHALL scan this machine and print, per option with items, the cleaner and option ids, file count and reclaimable size, followed by the total and any issues. `--json` SHALL print the same data as JSON, `--cleaner <id>` (repeatable) SHALL limit the scan and `--timings` SHALL print the elapsed time to standard error. It SHALL exit 0 on success.

#### Scenario: JSON output
- **WHEN** `flushr scan --json --cleaner windows_explorer` runs
- **THEN** the output is a JSON object with an `options` list, a `total` and an `issues` list, and the exit code is 0
