## ADDED Requirements

### Requirement: Project roots are absolute paths
`cleaning.project_roots` SHALL accept only absolute Windows paths, stored like custom locations (backslashes, no trailing separator, repeats ignored case-insensitively). An empty list means the automatic roots of the scan engine.

#### Scenario: Relative path
- **WHEN** `cleaning.project_roots` is set to `src`
- **THEN** the update is rejected and the list is unchanged

#### Scenario: Duplicates
- **WHEN** `cleaning.project_roots` is set to `D:\Code\`, `d:/code` and `C:\Repos`
- **THEN** the list holds `D:\Code` and `C:\Repos`

## MODIFIED Requirements

### Requirement: Settings have safe defaults
The system SHALL provide the settings of DESIGN.md §6 under dotted keys in four sections (`general`, `cleaning`, `updates`, `advanced`), each with a default that keeps flushr conservative: nothing risky, expert or community is on until the user turns it on.

#### Scenario: First start
- **WHEN** the config folder has no `settings.toml`
- **THEN** every setting has its default value and no notice is raised

#### Scenario: Default values
- **WHEN** the defaults are listed
- **THEN** they are `general.theme` = `system` (`system`, `paper`, `ink`), `general.units` = `iec` (`iec`, `si`), `general.language` = `auto` (`auto`, `en`), `general.remember_window` = true, `cleaning.only_installed` = true, `cleaning.close_after_flush` = false, `cleaning.confirm` = `hold` (`hold`, `type`), `cleaning.expert` = false, `cleaning.custom_locations` = empty, `cleaning.project_roots` = empty, `updates.check` = true, `updates.beta` = false, `updates.community_cleaners` = false, `advanced.debug_log` = false
