## MODIFIED Requirements

### Requirement: Docker objects are pruned through the Docker Engine API
Running a Docker native command SHALL send one fixed request: `POST /v1.44/build/prune?all=true`, `POST /v1.44/images/prune` with filter `dangling=true` or `dangling=false`, or `POST /v1.44/volumes/prune` with no filter, so named volumes are never pruned. Each request SHALL time out. An engine error SHALL fail the item with the engine's message. A successful prune SHALL report the engine's `SpaceReclaimed` as the bytes freed; an answer without it SHALL leave the planned bytes. flushr SHALL NOT start, stop or restart Docker.

#### Scenario: Prune refused
- **WHEN** the engine answers a build cache prune with status 409 and message `a prune operation is already running`
- **THEN** the item fails with `Docker: a prune operation is already running`

#### Scenario: Volumes stay named
- **WHEN** anonymous volumes are pruned
- **THEN** the request is `POST /v1.44/volumes/prune` without the `all` filter

#### Scenario: Measured prune
- **WHEN** a planned unused-images item of 600 bytes is pruned and the engine answers with `SpaceReclaimed` 123456
- **THEN** the option reports 123,456 bytes freed

#### Scenario: Answer without a figure
- **WHEN** the engine answers a prune with a body that has no `SpaceReclaimed`
- **THEN** the option reports the planned bytes as freed
