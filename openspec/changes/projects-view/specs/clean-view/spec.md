## ADDED Requirements

### Requirement: Project artifacts are chosen one by one
An artifact found by the project scan SHALL be on the receipt only when its kind (an option of the Projects source) is selected and, unless the owner switched it by hand, its project has not changed for more than `cleaning.project_idle_days`. A project whose last change is unknown counts as active. Hand switches SHALL be kept in memory, by folder, until flushr closes. Selected sizes in the Clean view SHALL count only the chosen artifacts; available sizes count everything found.

#### Scenario: Idle project on, active project off
- **WHEN** the scan finds `node_modules` in a project unchanged for 90 days and in one changed today, with the default 30 days
- **THEN** the first is on the receipt, the second is not, and the Projects row reads `1 of 2 projects on`

#### Scenario: Hand switch wins
- **WHEN** the owner switches on the artifact of the active project and switches off the idle project
- **THEN** only the active project's artifact is on the receipt, also after a rescan

#### Scenario: Kind off
- **WHEN** the owner turns the `node_modules` kind off
- **THEN** no `node_modules` folder is on the receipt, whatever its project's activity or hand switch

### Requirement: The Projects row opens its own view
The Projects row in Developer tools SHALL open the Projects view instead of expanding (click or `Enter`). The view SHALL replace the hero and the source list while the receipt, Flush and the status bar stay. *Back* or `Esc` returns to the Clean view; an open project closes first.

#### Scenario: Content
- **WHEN** the Projects view is open after a scan
- **THEN** it shows the selected total, how many projects are idle, the folders to look in (`All fixed drives` when none is set) with *Add folder*, the idle threshold, one chip per kind and the projects grouped by folder with their artifacts

#### Scenario: Open and return
- **WHEN** the owner presses `Enter` on the Projects row, then `Esc`
- **THEN** the Projects view opens with the receipt beside it, and `Esc` returns to the Clean view with the Projects row focused

#### Scenario: Keyboard in the list
- **WHEN** a project row has focus
- **THEN** arrows move between rows, `Space` switches the project (all its artifacts), `Enter` opens its artifact lines and `Space` on an artifact line switches that folder

#### Scenario: Folders change
- **WHEN** the owner adds a folder to look in
- **THEN** it is saved in `cleaning.project_roots` and a scan starts
