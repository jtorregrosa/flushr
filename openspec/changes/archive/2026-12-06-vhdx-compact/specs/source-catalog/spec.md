## ADDED Requirements

### Requirement: Virtual disk options are slow and off by default
The `virtual_disks` source SHALL be in category `dev`, and both its options SHALL carry `SLOW` (caution) and be off by default.

#### Scenario: Virtual disk defaults
- **WHEN** the catalog is built from the shipped rules
- **THEN** `virtual_disks/docker_disk` and `virtual_disks/wsl_disks` are tagged `SLOW` and off by default
