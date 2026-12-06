## 1. Engine

- [x] 1.1 `NativeCommand::DockerStoppedContainers`; df containers parsed; measurement and `/containers/prune`; unit tests
- [x] 1.2 Executor: native-only options of one source run in plan order; the Docker flush test checks the order

## 2. Rules and catalog

- [x] 2.1 `stopped_containers` first in `rules/docker_engine.xml`; snapshot
- [x] 2.2 Catalog row `IRREVERSIBLE` danger, off

## 3. Docs and checks

- [x] 3.1 DESIGN.md §7
- [x] 3.2 Owner's machine: scan and dry run only (314 MiB of stopped containers)
- [x] 3.3 `pwsh scripts/ci.ps1` green
