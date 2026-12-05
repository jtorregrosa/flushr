## MODIFIED Requirements

### Requirement: Release builds run as administrator
The release executable SHALL declare `requireAdministrator` in its application manifest, so Windows asks for consent before it starts. Development and test builds SHALL keep the default manifest and run unelevated. Every way the installed app is started (the installer's *Run flushr* box, the relaunch after an update, and the Start menu and desktop shortcuts) SHALL end with flushr running elevated, after the consent prompt where the starting process is unelevated.

#### Scenario: Release start
- **WHEN** the installed app is started from the Start menu
- **THEN** Windows shows the consent prompt and the app runs elevated

#### Scenario: Desktop shortcut
- **WHEN** the desktop shortcut is opened
- **THEN** Windows shows the consent prompt and the app runs elevated

#### Scenario: Installer finish page
- **WHEN** an unelevated user finishes the installer with *Run flushr* checked
- **THEN** Windows shows the consent prompt and the app runs elevated

#### Scenario: Relaunch after an update
- **WHEN** *Install and restart* installs a newer version
- **THEN** the new installer runs elevated, as the app was, and starts the app elevated again without another prompt

#### Scenario: Development run
- **WHEN** `pnpm dev` starts the app from an unelevated terminal
- **THEN** the app runs unelevated and scans by walking folders
