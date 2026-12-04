## MODIFIED Requirements

### Requirement: Safe defaults
An option SHALL be selected by default only when it has no risk tag, all of its actions are supported, it does not need administrator rights, it is not Expert-only and it does not come from a community source.

#### Scenario: Default selection of Chrome
- **WHEN** the catalog is built from the shipped rules
- **THEN** `google_chrome/crash_reports` is on by default and `google_chrome/cookies`, `google_chrome/passwords` and `google_chrome/cache` (one of its actions is unsupported) are off

#### Scenario: Administrator-only option
- **WHEN** an option is marked as needing administrator rights
- **THEN** it is off by default even without a risk tag

#### Scenario: Unsupported option
- **WHEN** an option contains an action whose command is unsupported
- **THEN** it is off by default and marked unsupported

#### Scenario: Community option
- **WHEN** a community source is added to the catalog
- **THEN** none of its options is on by default

## ADDED Requirements

### Requirement: Community sources join the catalog
The catalog SHALL accept community sources together with their categories. These sources SHALL be marked as community and ordered with the other sources. They SHALL need no curated catalog data and SHALL raise no catalog issues. A community option with a warning SHALL carry tag `IRREVERSIBLE` with level `caution` and SHALL expose the warning unchanged. Other community options SHALL carry no tag.

#### Scenario: Community source in the catalog
- **WHEN** source `winapp2_thorium_web_browser` with category `browsers` is added
- **THEN** it appears among the browsers, marked community, and the catalog issue list does not grow

#### Scenario: Community warning
- **WHEN** a community option has the warning `This will also delete all app-specific settings.`
- **THEN** it has tag `IRREVERSIBLE` with level `caution` and that warning
