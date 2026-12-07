## MODIFIED Requirements

### Requirement: The Projects row opens its own view
The Projects row in Developer tools SHALL open the Projects view instead of expanding (click or `Enter`). The view SHALL replace the hero and the source list while the receipt, Flush and the status bar stay. *Back* or `Esc` returns to the Clean view; an open project closes first. Besides the *Back* that replaces *Settings* in the top bar, the view's header SHALL start with a *‹ Back* button before its `PROJECTS` eyebrow.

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

#### Scenario: Back from the header
- **WHEN** the Projects view is open and the owner clicks *‹ Back* in its header
- **THEN** the Clean view returns
