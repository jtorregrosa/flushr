# settings Specification

## Purpose
Define how flushr stores user preferences and remembered selections: safe defaults, a versioned TOML file in the per-user config folder, recovery from damaged files without stopping the app, changes saved at once, and command-line access.

## Requirements

### Requirement: Settings have safe defaults
The system SHALL provide the settings of DESIGN.md §6 under dotted keys in four sections (`general`, `cleaning`, `updates`, `advanced`), each with a default that keeps flushr conservative: nothing risky or community is on until the user turns it on.

#### Scenario: First start
- **WHEN** the config folder has no `settings.toml`
- **THEN** every setting has its default value and no notice is raised

#### Scenario: Default values
- **WHEN** the defaults are listed
- **THEN** they are `general.theme` = `system` (`system`, `paper`, `ink`), `general.units` = `iec` (`iec`, `si`), `general.language` = `auto` (`auto`, `en`), `general.remember_window` = true, `cleaning.only_installed` = true, `cleaning.close_after_flush` = false, `cleaning.confirm` = `hold` (`hold`, `type`), `cleaning.custom_locations` = empty, `cleaning.project_idle_days` = 30, `cleaning.project_roots` = empty, `updates.check` = true, `updates.beta` = false, `updates.community_cleaners` = false, `advanced.debug_log` = false

### Requirement: Settings are stored as versioned TOML
The system SHALL store settings as `settings.toml` in the config folder, with a top-level `version` = 1 and one table per section, written atomically. A missing key SHALL take its default, a missing `version` SHALL be read as the current version, and unknown keys SHALL be ignored.

#### Scenario: Partial file
- **WHEN** `settings.toml` contains only `[cleaning]` with `confirm = "type"`
- **THEN** typed confirmation is on and every other setting has its default

#### Scenario: Removed Expert key
- **WHEN** `settings.toml` contains `[cleaning]` with `expert = true` and `confirm = "type"`
- **THEN** the file loads without a notice, `expert` is ignored and typed confirmation is on

#### Scenario: Round trip
- **WHEN** settings are saved and loaded again
- **THEN** the loaded settings equal the saved ones and no temporary file remains

### Requirement: Damaged settings never stop the app
When `settings.toml` cannot be read as settings (invalid TOML, a value of the wrong type or outside its choices, or a `version` newer than supported), the system SHALL move the file to a backup named `settings.toml.<seconds>.bak` in the same folder, use the defaults, and report the backup path and the reason to the caller. If the backup cannot be made, the system SHALL still use the defaults and report the reason.

#### Scenario: Corrupt file
- **WHEN** `settings.toml` contains `not = [toml`
- **THEN** loading returns the defaults, a backup holding the original text exists, and the reason is reported

#### Scenario: Newer version
- **WHEN** `settings.toml` has `version = 2`
- **THEN** loading returns the defaults and reports that the file is from a newer version, keeping it as a backup

#### Scenario: Value outside its choices
- **WHEN** `settings.toml` has `theme = "neon"` under `[general]`
- **THEN** loading returns the defaults and keeps the file as a backup

### Requirement: Custom locations are absolute paths
The system SHALL accept as custom locations only absolute Windows paths (`C:\…` or `\\server\share\…`), store them with backslashes and without a trailing separator, and ignore a path that is already listed, compared case-insensitively.

#### Scenario: Relative path
- **WHEN** a custom location `logs\old` is set
- **THEN** the update is rejected and the list is unchanged

#### Scenario: Duplicate path
- **WHEN** the custom locations are set to `C:\Logs` and `c:/logs/`
- **THEN** the list holds only `C:\Logs`

### Requirement: Selections are remembered per source
The system SHALL store the per-source selection (selected options and the remembered set) in `selections.json` in the config folder, keyed by cleaner id, written atomically. A missing file SHALL be an empty map, and a damaged file SHALL be moved to a backup and treated as empty, reporting the reason.

#### Scenario: Restore after restart
- **WHEN** the selection of `google_chrome` with `cookies` selected is saved and loaded again
- **THEN** `google_chrome` has `cookies` selected

#### Scenario: Damaged selections
- **WHEN** `selections.json` contains `[1, 2]`
- **THEN** loading returns no selections, reports the reason and keeps the file as a backup

### Requirement: Settings from the command line
The system SHALL provide `flushr settings [--json]` to print every setting with its dotted key, `flushr settings set <key> <value>` to change one (values in TOML syntax, bare words read as text), and `flushr settings reset` to restore the defaults. A rejected update SHALL exit with code 2. A recovery from a damaged file SHALL be reported on standard error. `flushr scan` and `flushr flush` SHALL print sizes in the configured units.

#### Scenario: Set and show
- **WHEN** the user runs `flushr settings set general.units si` and then `flushr settings --json`
- **THEN** the JSON shows `general.units` as `si` and both commands exit with code 0

#### Scenario: Unknown key
- **WHEN** the user runs `flushr settings set general.colour red`
- **THEN** the command exits with code 2 and nothing is saved

### Requirement: Project roots are absolute paths
`cleaning.project_roots` SHALL accept only absolute Windows paths, stored like custom locations (backslashes, no trailing separator, repeats ignored case-insensitively). An empty list means the automatic roots of the scan engine.

#### Scenario: Relative path
- **WHEN** `cleaning.project_roots` is set to `src`
- **THEN** the update is rejected and the list is unchanged

#### Scenario: Duplicates
- **WHEN** `cleaning.project_roots` is set to `D:\Code\`, `d:/code` and `C:\Repos`
- **THEN** the list holds `D:\Code` and `C:\Repos`

### Requirement: Project idle days stay in range
`cleaning.project_idle_days` SHALL hold a whole number of days from 1 to 3650. A project counts as idle when it has not changed for more than that many days.

#### Scenario: Out of range
- **WHEN** `cleaning.project_idle_days` is set to `0` or `4000`
- **THEN** the update is rejected and the value is unchanged

#### Scenario: Damaged file
- **WHEN** `settings.toml` holds `project_idle_days = 0`
- **THEN** the file is treated as damaged and the defaults are used, as for any invalid value

### Requirement: Setting changes apply at once
The system SHALL update one setting at a time by its dotted key, validate the new value, and save immediately. An unknown key or an invalid value SHALL be rejected with a message, and neither the model nor the file SHALL change.

#### Scenario: Turn on close after flushing
- **WHEN** `cleaning.close_after_flush` is set to `true`
- **THEN** the setting is on and `settings.toml` already contains it

#### Scenario: Removed key
- **WHEN** `cleaning.expert` is set to `true`
- **THEN** the update is rejected as an unknown key

#### Scenario: Invalid value
- **WHEN** `general.units` is set to `bits`
- **THEN** the update is rejected naming the allowed values and `settings.toml` is unchanged
