## MODIFIED Requirements

### Requirement: The virtual disks cleaner ships
The shipped rule set SHALL include a flushr-authored `virtual_disks` cleaner labelled `Virtual disks` with options `docker_disk` (`flushr.vhdx.docker`) and `wsl_disks` (`flushr.vhdx.wsl`), each with a warning that compaction can take minutes. The cleaner SHALL have no running detectors: its native commands check each disk themselves, so a running distribution or Docker Desktop leaves only its own disks alone.

#### Scenario: WSL running
- **WHEN** the process `vmmemWSL` runs and a flush selects `virtual_disks/wsl_disks`
- **THEN** the source is not blocked, and only the disks held open are skipped
