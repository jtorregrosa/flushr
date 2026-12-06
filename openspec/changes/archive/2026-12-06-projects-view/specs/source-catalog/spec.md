## MODIFIED Requirements

### Requirement: Safe defaults
An option SHALL be selected by default only when it has no risk tag, all of its actions are supported, it does not need administrator rights, it is not Expert-only and it does not come from a community source. A catalog entry MAY declare `default = true` for an option with a risk tag whose cost is only rebuilding or downloading again; it is then on by default if it meets the other conditions.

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
