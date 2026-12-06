## REMOVED Requirements

### Requirement: Absent sources can be hidden
**Reason**: It hides sources behind Expert mode, which is removed.
**Migration**: Replaced by "Sources not installed can be hidden", the same rule without Expert mode.

## MODIFIED Requirements

### Requirement: One source per cleaner
The catalog SHALL expose one source per loaded cleaner, with the cleaner id, its label, a category and its options in rule order. Sources SHALL be ordered by category (`system`, `browsers`, `apps`, `dev`, `media`, `other`), then with source `system` ahead of the rest of its category, then by label, case-insensitively.

#### Scenario: Chrome is a browser source
- **WHEN** the catalog is built from the shipped rules
- **THEN** source `google_chrome` has label `Google Chrome`, category `browsers`, and the same option ids as the cleaner

#### Scenario: System comes first
- **WHEN** the catalog is built from the shipped rules
- **THEN** the first source is `system`, ahead of `leftovers` in the same category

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

### Requirement: Catalog can be inspected from the command line
The `flushr catalog` command SHALL list the sources grouped by category with each option's id, label, risk tag and level, default state and unsupported/administrator markers, and print any catalog issues. `--json` SHALL print the same as JSON. It SHALL exit with a non-zero status when the catalog reports issues.

#### Scenario: Listing the catalog
- **WHEN** the user runs `flushr catalog --json`
- **THEN** the output contains source `google_chrome` in category `browsers` with option `passwords` tagged `IRREVERSIBLE` and the process exits with status 0

#### Scenario: No deep scan
- **WHEN** the user runs `flushr catalog --json`
- **THEN** no source has id `deepscan` and no source or option has an `expert` field

## ADDED Requirements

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
