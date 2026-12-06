## MODIFIED Requirements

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

## REMOVED Requirements

### Requirement: Changes apply at once
**Reason**: Its example scenario turns on the removed Expert mode.
**Migration**: Replaced by "Setting changes apply at once", the same rule with current keys.

## ADDED Requirements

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
