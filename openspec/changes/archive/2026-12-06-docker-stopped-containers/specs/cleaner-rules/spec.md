## MODIFIED Requirements

### Requirement: The Docker engine cleaner ships
The shipped rule set SHALL include a flushr-authored `docker_engine` cleaner labelled `Docker engine` with options `stopped_containers`, `build_cache`, `dangling_images`, `unused_images` and `anonymous_volumes`, in that order, each using only its `flushr.docker.*` native command. `stopped_containers`, `build_cache`, `unused_images` and `anonymous_volumes` SHALL carry a warning.

#### Scenario: Shipped Docker cleaner
- **WHEN** the embedded rules are loaded
- **THEN** cleaner `docker_engine` is present with those five options, `stopped_containers` first, and no file action
