## ADDED Requirements

### Requirement: Native options of one source run in order
A flush SHALL run options in parallel, except the options of one source whose items are all native: those SHALL run one after another, in plan order, while other options keep running in parallel.

#### Scenario: Containers before images
- **WHEN** a plan holds `docker_engine/stopped_containers` and `docker_engine/unused_images`
- **THEN** the stopped containers are pruned before the image prune starts, and never at the same time
