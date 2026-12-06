## ADDED Requirements

### Requirement: The virtual disks cleaner ships
The shipped rule set SHALL include a flushr-authored `virtual_disks` cleaner labelled `Virtual disks` with options `docker_disk` (`flushr.vhdx.docker`) and `wsl_disks` (`flushr.vhdx.wsl`), each with a warning that compaction can take minutes, and running detectors for `vmmemWSL`, `vmmem`, `Docker Desktop.exe` and `com.docker.backend.exe`, so the source is skipped while WSL or Docker Desktop runs.

#### Scenario: WSL running
- **WHEN** the process `vmmemWSL` runs and a flush selects `virtual_disks/wsl_disks`
- **THEN** the source is skipped with the running notice and no disk is opened
