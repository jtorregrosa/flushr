## ADDED Requirements

### Requirement: Project idle days stay in range
`cleaning.project_idle_days` SHALL hold a whole number of days from 1 to 3650. A project counts as idle when it has not changed for more than that many days.

#### Scenario: Out of range
- **WHEN** `cleaning.project_idle_days` is set to `0` or `4000`
- **THEN** the update is rejected and the value is unchanged

#### Scenario: Damaged file
- **WHEN** `settings.toml` holds `project_idle_days = 0`
- **THEN** the file is treated as damaged and the defaults are used, as for any invalid value

## MODIFIED Requirements

### Requirement: Settings have safe defaults
The system SHALL provide the settings of DESIGN.md §6 under dotted keys in four sections (`general`, `cleaning`, `updates`, `advanced`), each with a default that keeps flushr conservative: nothing risky, expert or community is on until the user turns it on.

#### Scenario: First start
- **WHEN** the config folder has no `settings.toml`
- **THEN** every setting has its default value and no notice is raised

#### Scenario: Default values
- **WHEN** the defaults are listed
- **THEN** they are `general.theme` = `system` (`system`, `paper`, `ink`), `general.units` = `iec` (`iec`, `si`), `general.language` = `auto` (`auto`, `en`), `general.remember_window` = true, `cleaning.only_installed` = true, `cleaning.close_after_flush` = false, `cleaning.confirm` = `hold` (`hold`, `type`), `cleaning.expert` = false, `cleaning.custom_locations` = empty, `cleaning.project_idle_days` = 30, `cleaning.project_roots` = empty, `updates.check` = true, `updates.beta` = false, `updates.community_cleaners` = false, `advanced.debug_log` = false
