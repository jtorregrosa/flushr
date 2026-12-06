## MODIFIED Requirements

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
