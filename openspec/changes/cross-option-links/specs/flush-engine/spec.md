## MODIFIED Requirements

### Requirement: Dry run uses the same plan
A dry run SHALL execute the same plan with the same checks and SHALL report what would be freed, deleted, skipped and refused, without changing the file system or the registry. A file with several hard links SHALL count, in a dry run, as it would in the flush: once, when the plan reaches its last link.

#### Scenario: Preview
- **WHEN** a plan is executed as a dry run
- **THEN** every planned file still exists afterwards and the reported bytes equal the bytes of the files that passed the checks

#### Scenario: Links over two options
- **GIVEN** `store\a` and `project\a` are the only links of a 40-byte file, in two selected options
- **WHEN** the plan is executed as a dry run
- **THEN** 40 bytes are reported once and both links still exist
