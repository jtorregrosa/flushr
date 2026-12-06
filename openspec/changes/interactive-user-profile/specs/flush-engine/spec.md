## ADDED Requirements

### Requirement: Flushes act on the signed-in user
A flush SHALL use the same user resolution as the scan: paths, `HKCU` registry deletions, running-application lock files and the protected user folders (Documents, Desktop, Music, Pictures, Videos) SHALL belong to the signed-in user when another account elevated the app.

#### Scenario: Protected folders of the signed-in user
- **GIVEN** user `ana` is signed in and the process runs as `admin`
- **WHEN** a plan contains an item inside `ana`'s Documents folder
- **THEN** the item is refused as protected
