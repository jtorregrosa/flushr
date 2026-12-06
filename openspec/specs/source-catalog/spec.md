# source-catalog Specification

## Purpose
Turn the loaded cleaner rules into the user-facing source list: one source per cleaner with a category, a risk tag on options with real side effects, safe default selections, a derived row toggle, and hiding of sources that are not installed.

## Requirements

### Requirement: One source per cleaner
The catalog SHALL expose one source per loaded cleaner, with the cleaner id, its label, a category and its options in rule order. Sources SHALL be ordered by category (`system`, `browsers`, `apps`, `dev`, `media`, `other`), then with source `system` ahead of the rest of its category, then by label, case-insensitively.

#### Scenario: Chrome is a browser source
- **WHEN** the catalog is built from the shipped rules
- **THEN** source `google_chrome` has label `Google Chrome`, category `browsers`, and the same option ids as the cleaner

#### Scenario: System comes first
- **WHEN** the catalog is built from the shipped rules
- **THEN** the first source is `system`, ahead of `leftovers` in the same category

### Requirement: Options carry a risk tag only when there is a real side effect
Each option SHALL carry at most one risk tag from `SIGNS OUT`, `LOSES TABS`, `LOSES DOWNLOADS`, `SLOW` and `IRREVERSIBLE`, with a level `caution` or `danger`, taken from the curated catalog data. Options without an entry SHALL carry no tag. The option's CleanerML warning text, when present, SHALL be exposed unchanged.

#### Scenario: Passwords are dangerous
- **WHEN** the catalog is built from the shipped rules
- **THEN** option `google_chrome/passwords` has tag `IRREVERSIBLE` with level `danger`

#### Scenario: Cookies sign out
- **WHEN** the catalog is built from the shipped rules
- **THEN** option `google_chrome/cookies` has tag `SIGNS OUT` with level `caution`

#### Scenario: Cache has no tag
- **WHEN** the catalog is built from the shipped rules
- **THEN** option `google_chrome/cache` has no risk tag

### Requirement: Safe defaults
An option SHALL be selected by default only when it has no risk tag, all of its actions are supported, it does not need administrator rights and it does not come from a community source. A catalog entry MAY declare `default = true` for an option with a risk tag whose cost is only rebuilding or downloading again; it is then on by default if it meets the other conditions.

#### Scenario: Default selection of Chrome
- **WHEN** the catalog is built from the shipped rules
- **THEN** `google_chrome/crash_reports` and `google_chrome/cache` are on by default and `google_chrome/cookies` and `google_chrome/passwords` are off

#### Scenario: Administrator-only option
- **WHEN** an option is marked as needing administrator rights
- **THEN** it is off by default even without a risk tag

#### Scenario: Unsupported option
- **WHEN** an option contains an action whose command is unsupported, such as `windows_explorer/thumbnails`
- **THEN** it is off by default and marked unsupported

#### Scenario: Community option
- **WHEN** a community source is added to the catalog
- **THEN** none of its options is on by default

#### Scenario: Project kinds
- **WHEN** the catalog is built from the shipped rules
- **THEN** `projects/node_modules` and `projects/rust_target` are on by default although tagged, and `projects/python_venv` is off

#### Scenario: Leftover files
- **WHEN** the catalog is built from the shipped rules
- **THEN** `leftovers/thumbs_db`, `leftovers/ds_store` and `leftovers/office_tmp` carry no risk tag and are on by default

### Requirement: Catalog data stays complete
Building the catalog from the shipped rules SHALL report no issues: every cleaner MUST have a category, every option with a CleanerML warning MUST have a risk entry, and every catalog entry MUST name an existing cleaner or option. Building from other rules SHALL report each gap as an issue and fall back to category `other` and no tag.

#### Scenario: Shipped data is complete
- **WHEN** the catalog is built from the shipped rules and catalog data
- **THEN** the issue list is empty

#### Scenario: Unknown cleaner
- **WHEN** a rule set contains cleaner `demo` that the catalog data does not list
- **THEN** source `demo` has category `other` and an issue names `demo`

#### Scenario: Stale entry
- **WHEN** the catalog data has a risk entry for an option that no loaded cleaner has
- **THEN** an issue names that entry

### Requirement: Row toggle is derived from options
A source row SHALL be on exactly when at least one of its options is selected. Turning a row on SHALL select the options remembered when it was last turned off, else the safe defaults, else every supported option. Turning a row off SHALL deselect and remember every selected option.

#### Scenario: First time on
- **WHEN** the user turns on a source row that has never been changed and whose defaults are `cache` and `history`
- **THEN** exactly `cache` and `history` are selected

#### Scenario: Restores last selection
- **GIVEN** a source with `cache` and `cookies` selected
- **WHEN** the user turns the row off and then on again
- **THEN** exactly `cache` and `cookies` are selected

#### Scenario: Last option off
- **WHEN** the user deselects the only selected option of a source
- **THEN** the row is off

#### Scenario: Detail text
- **WHEN** a source has 15 options and 1 is selected
- **THEN** its detail reads `1 of 15 on`

### Requirement: Unsupported options cannot be selected
Selecting an option that is marked unsupported SHALL have no effect.

#### Scenario: Selecting an unsupported option
- **WHEN** the user selects an unsupported option
- **THEN** the source selection is unchanged

### Requirement: Catalog can be inspected from the command line
The `flushr catalog` command SHALL list the sources grouped by category with each option's id, label, risk tag and level, default state and unsupported/administrator markers, and print any catalog issues. `--json` SHALL print the same as JSON. It SHALL exit with a non-zero status when the catalog reports issues.

#### Scenario: Listing the catalog
- **WHEN** the user runs `flushr catalog --json`
- **THEN** the output contains source `google_chrome` in category `browsers` with option `passwords` tagged `IRREVERSIBLE` and the process exits with status 0

#### Scenario: No deep scan
- **WHEN** the user runs `flushr catalog --json`
- **THEN** no source has id `deepscan` and no source or option has an `expert` field

### Requirement: Community sources join the catalog
The catalog SHALL accept community sources together with their categories. These sources SHALL be marked as community and ordered with the other sources. They SHALL need no curated catalog data and SHALL raise no catalog issues. A community option with a warning SHALL carry tag `IRREVERSIBLE` with level `caution` and SHALL expose the warning unchanged. Other community options SHALL carry no tag.

#### Scenario: Community source in the catalog
- **WHEN** source `winapp2_thorium_web_browser` with category `browsers` is added
- **THEN** it appears among the browsers, marked community, and the catalog issue list does not grow

#### Scenario: Community warning
- **WHEN** a community option has the warning `This will also delete all app-specific settings.`
- **THEN** it has tag `IRREVERSIBLE` with level `caution` and that warning

### Requirement: Developer tool caches are tagged by their cost
Developer tool cache options SHALL be in the Developer tools category. Package caches (downloads that a project fetches again) SHALL carry `LOSES DOWNLOADS`; build caches and IDE indexes (rebuilt locally) SHALL carry `SLOW`. Logs and download caches with no side effect SHALL carry no tag.

#### Scenario: Package cache off by default
- **WHEN** the catalog is built
- **THEN** `npm` › `cache` is tagged `LOSES DOWNLOADS` and off by default, and `npm` › `logs` is untagged and on by default

#### Scenario: Build cache
- **WHEN** the catalog is built
- **THEN** `gradle` › `build_cache` is tagged `SLOW` and off by default

### Requirement: Sources not installed can be hidden
A source SHALL be present when the last scan found at least one item for any of its options. When *Show only installed apps* is on, sources that are not present SHALL be hidden, except `system`, which is always shown. No source SHALL be hidden behind a global mode.

#### Scenario: App not installed
- **GIVEN** *Show only installed apps* is on
- **WHEN** the scan found no items for any option of `opera`
- **THEN** `opera` is not in the visible sources

### Requirement: Catalog data has no Expert flag
The curated catalog data SHALL NOT accept an `expert` field on a cleaner entry; parsing such data SHALL fail like any unknown field.

#### Scenario: Old catalog row
- **WHEN** catalog data containing `[x]` with `category = "apps"` and `expert = true` is parsed
- **THEN** parsing fails

### Requirement: Docker engine options are tagged by their cost
The `docker_engine` source SHALL be in category `dev`. `build_cache` SHALL carry `SLOW` (caution) and be on by default, because its only cost is slower rebuilds; `dangling_images` SHALL carry no tag; `unused_images` SHALL carry `LOSES DOWNLOADS` (caution); `anonymous_volumes` and `stopped_containers` SHALL carry `IRREVERSIBLE` (danger).

#### Scenario: Docker defaults
- **WHEN** the catalog is built from the shipped rules
- **THEN** `docker_engine/build_cache` and `docker_engine/dangling_images` are on by default and `docker_engine/unused_images`, `docker_engine/anonymous_volumes` and `docker_engine/stopped_containers` are off

### Requirement: Virtual disk options are slow and off by default
The `virtual_disks` source SHALL be in category `dev`, and both its options SHALL carry `SLOW` (caution) and be off by default.

#### Scenario: Virtual disk defaults
- **WHEN** the catalog is built from the shipped rules
- **THEN** `virtual_disks/docker_disk` and `virtual_disks/wsl_disks` are tagged `SLOW` and off by default
