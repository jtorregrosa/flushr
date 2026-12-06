## ADDED Requirements

### Requirement: Developer tool caches are tagged by their cost
Developer tool cache options SHALL be in the Developer tools category. Package caches (downloads that a project fetches again) SHALL carry `LOSES DOWNLOADS`; build caches and IDE indexes (rebuilt locally) SHALL carry `SLOW`. Logs and download caches with no side effect SHALL carry no tag.

#### Scenario: Package cache off by default
- **WHEN** the catalog is built
- **THEN** `npm` › `cache` is tagged `LOSES DOWNLOADS` and off by default, and `npm` › `logs` is untagged and on by default

#### Scenario: Build cache
- **WHEN** the catalog is built
- **THEN** `gradle` › `build_cache` is tagged `SLOW` and off by default
