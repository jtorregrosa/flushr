## ADDED Requirements

### Requirement: Docker objects are measured through the Docker Engine API
The native commands `flushr.docker.build_cache`, `flushr.docker.dangling_images`, `flushr.docker.unused_images` and `flushr.docker.anonymous_volumes` SHALL be measured with one `GET /v1.44/system/df` request to Docker Desktop's engine pipe per scan, without starting any program. Build cache SHALL count records neither in use nor shared; dangling images SHALL count untagged images no container uses; unused images SHALL count tagged images no container uses; both image counts SHALL use each image's size minus its shared size. Anonymous volumes SHALL count volumes labelled `com.docker.volume.anonymous` that no container references. A command with nothing to free SHALL find nothing. When the engine pipe is missing and Docker Desktop is installed, the probe SHALL fail with `Docker Desktop is not running`; when Docker Desktop is not installed it SHALL find nothing.

#### Scenario: Measured engine
- **GIVEN** the engine reports an unused tagged image of 1000 bytes sharing 400, a named volume of 4096 bytes with no reference, and an unshared build cache record of 700 bytes not in use
- **WHEN** the Docker commands are probed
- **THEN** unused images measure 600 bytes, build cache 700 bytes, and anonymous volumes nothing

#### Scenario: Engine stopped
- **WHEN** Docker Desktop is installed, its engine is not running, and `flushr scan --cleaner docker_engine` runs
- **THEN** the report has no items and four issues reading `Docker Desktop is not running`

#### Scenario: Docker not installed
- **WHEN** Docker Desktop is not installed and the shipped rules are scanned
- **THEN** the Docker commands find nothing and raise no issue

### Requirement: Docker objects are pruned through the Docker Engine API
Running a Docker native command SHALL send one fixed request: `POST /v1.44/build/prune?all=true`, `POST /v1.44/images/prune` with filter `dangling=true` or `dangling=false`, or `POST /v1.44/volumes/prune` with no filter, so named volumes are never pruned. Each request SHALL time out. An engine error SHALL fail the item with the engine's message. flushr SHALL NOT start, stop or restart Docker.

#### Scenario: Prune refused
- **WHEN** the engine answers a build cache prune with status 409 and message `a prune operation is already running`
- **THEN** the item fails with `Docker: a prune operation is already running`

#### Scenario: Volumes stay named
- **WHEN** anonymous volumes are pruned
- **THEN** the request is `POST /v1.44/volumes/prune` without the `all` filter
