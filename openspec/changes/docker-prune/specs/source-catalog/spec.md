## ADDED Requirements

### Requirement: Docker engine options are tagged by their cost
The `docker_engine` source SHALL be in category `dev`. `build_cache` SHALL carry `SLOW` (caution) and be on by default, because its only cost is slower rebuilds; `dangling_images` SHALL carry no tag; `unused_images` SHALL carry `LOSES DOWNLOADS` (caution); `anonymous_volumes` SHALL carry `IRREVERSIBLE` (danger).

#### Scenario: Docker defaults
- **WHEN** the catalog is built from the shipped rules
- **THEN** `docker_engine/build_cache` and `docker_engine/dangling_images` are on by default and `docker_engine/unused_images` and `docker_engine/anonymous_volumes` are off
