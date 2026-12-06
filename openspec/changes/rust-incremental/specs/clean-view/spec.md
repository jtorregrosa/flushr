## MODIFIED Requirements

### Requirement: Project artifacts are chosen one by one
An artifact found by the project scan SHALL be on the receipt only when its kind (an option of the Projects source) is selected and, unless the owner switched it by hand, its project has not changed for more than `cleaning.project_idle_days`. A project whose last change is unknown counts as active. Hand switches SHALL be kept in memory, by folder, until flushr closes. Selected sizes in the Clean view SHALL count only the chosen artifacts, and a chosen artifact inside another chosen artifact of a selected kind SHALL count as part of the outer one only; available sizes count everything found.

#### Scenario: Idle project on, active project off
- **WHEN** the scan finds `node_modules` in a project unchanged for 90 days and in one changed today, with the default 30 days
- **THEN** the first is on the receipt, the second is not, and the Projects row reads `1 of 2 projects on`

#### Scenario: Hand switch wins
- **WHEN** the owner switches on the artifact of the active project and switches off the idle project
- **THEN** only the active project's artifact is on the receipt, also after a rescan

#### Scenario: Kind off
- **WHEN** the owner turns the `node_modules` kind off
- **THEN** no `node_modules` folder is on the receipt, whatever its project's activity or hand switch

#### Scenario: Incremental cache inside target
- **WHEN** a project's `target` (110 MiB) holds `debug\incremental` (45 MiB) and both kinds are on
- **THEN** the receipt counts 110 MiB for the project, and 45 MiB when only `rust_incremental` is on
