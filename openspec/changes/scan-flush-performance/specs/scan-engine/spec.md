## MODIFIED Requirements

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

### Requirement: Command-line scan
`flushr scan` SHALL scan this machine and print, per option with items, the cleaner and option ids, file count and reclaimable size, followed by the total and any issues. `--json` SHALL print the same data as JSON, `--cleaner <id>` (repeatable) SHALL limit the scan and `--timings` SHALL print to standard error the elapsed time and the 15 slowest options with their times. It SHALL exit 0 on success.

#### Scenario: JSON output
- **WHEN** `flushr scan --json --cleaner windows_explorer` runs
- **THEN** the output is a JSON object with an `options` list, a `total` and an `issues` list, and the exit code is 0

#### Scenario: Timings
- **WHEN** `flushr scan --timings` runs
- **THEN** standard error shows the total time followed by up to 15 `cleaner/option` lines, slowest first
