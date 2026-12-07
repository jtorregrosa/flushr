## MODIFIED Requirements

### Requirement: Docker objects are measured through the Docker Engine API
The native commands `flushr.docker.build_cache`, `flushr.docker.dangling_images`, `flushr.docker.unused_images`, `flushr.docker.anonymous_volumes` and `flushr.docker.stopped_containers` SHALL be measured with one `GET /v1.44/system/df` request to Docker Desktop's engine pipe per scan, without starting any program. Build cache SHALL count records neither in use nor shared; dangling images SHALL count untagged images no container uses; unused images SHALL count tagged images no container uses; both image counts SHALL use each image's size minus its shared size. Anonymous volumes SHALL count volumes labelled `com.docker.volume.anonymous` that no container references. Stopped containers SHALL count the writable-layer size of containers in state `created`, `exited` or `dead`, never `running`, `paused` or `restarting`. A command with nothing to free SHALL find nothing. When the engine pipe is missing and Docker Desktop is installed, the probe SHALL fail with `Docker Desktop is not running`; when Docker Desktop is not installed it SHALL find nothing. When Docker Desktop runs with its engine stopped (its pipe answers HTTP 500 with an empty body), the probe and the prune SHALL fail with `Docker Desktop's engine is stopped`; a 500 that carries the engine's message SHALL keep that message.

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

#### Scenario: Stopped containers
- **GIVEN** the engine reports an exited container of 120 bytes, a running one of 9000 and a paused one of 500
- **WHEN** the stopped-containers command is probed
- **THEN** it measures 120 bytes

#### Scenario: Engine stopped, app running
- **WHEN** Docker Desktop runs, its engine is stopped, and `flushr scan --cleaner docker_engine` runs
- **THEN** the report has no items and its issues read `Docker Desktop's engine is stopped`
