## ADDED Requirements

### Requirement: Release builds run as administrator
The release executable SHALL declare `requireAdministrator` in its application manifest, so Windows asks for consent before it starts. Development and test builds SHALL keep the default manifest and run unelevated.

#### Scenario: Release start
- **WHEN** the installed app is started from the Start menu
- **THEN** Windows shows the consent prompt and the app runs elevated

#### Scenario: Development run
- **WHEN** `pnpm dev` starts the app from an unelevated terminal
- **THEN** the app runs unelevated and scans by walking folders
