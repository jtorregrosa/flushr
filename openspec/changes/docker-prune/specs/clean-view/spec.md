## ADDED Requirements

### Requirement: Sources the scan could not reach are skipped with a notice
When every option of a source failed in the last scan with an issue from a native command, the Clean view SHALL show a *SKIPPED* notice reading `<Source> is left alone: <reason>.`, with the probe's message as the reason. A source with only some options failing SHALL get no notice.

#### Scenario: Docker Desktop stopped
- **WHEN** the scan could not reach the Docker engine because Docker Desktop is not running
- **THEN** a *SKIPPED* notice reads `Docker engine is left alone: Docker Desktop is not running.`

#### Scenario: One option failed
- **WHEN** one native option of a source with several options failed
- **THEN** no notice is shown for that source
