## MODIFIED Requirements

### Requirement: Filters narrow the result
`regex` and `nregex` SHALL be tested against the item's file name and `wholeregex` and `nwholeregex` against its full path, case-insensitively, keeping items that match the positive and do not match the negative patterns. `type="f"` SHALL keep only files and `type="d"` only folders. An action's exclusions SHALL be expanded like action paths and matched case-insensitively. An exclusion without name patterns SHALL remove items whose path, or any parent folder of it, matches the exclusion path. An exclusion with name patterns SHALL remove files whose parent folder, or any folder above it, matches the exclusion path and whose file name matches one of the patterns.

#### Scenario: Name filter
- **WHEN** a `walk.files` action with `regex="\.tmp$"` scans a folder with `a.tmp` and `b.dat`
- **THEN** only `a.tmp` is yielded

#### Scenario: Type filter
- **WHEN** a `glob` action with `type="d"` matches a file and a folder
- **THEN** only the folder is yielded

#### Scenario: Excluded folder
- **GIVEN** an action walking `%LocalAppData%\App` with an exclusion `%LocalAppData%\App\Keep`
- **WHEN** the folder holds `a.tmp` and `Keep\b.tmp`
- **THEN** `a.tmp` is yielded and nothing under `Keep` is

#### Scenario: Excluded file pattern
- **GIVEN** an action walking `%LocalAppData%\App` with an exclusion `%LocalAppData%\App\*` limited to `*.db`
- **WHEN** the folder holds `x\a.db` and `x\a.tmp`
- **THEN** only `x\a.tmp` is yielded

## ADDED Requirements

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
