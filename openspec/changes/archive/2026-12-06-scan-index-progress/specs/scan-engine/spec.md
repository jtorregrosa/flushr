## MODIFIED Requirements

### Requirement: One NTFS index per volume and scan
When the scanner is given access to NTFS volumes, it SHALL read the file records of every NTFS volume holding a walk root or a deep root once per scan, before walking, and walk and deep searches SHALL list folders on that volume from the index. File and glob searches SHALL NOT use it. The index SHALL NOT outlive the scan. The scanner SHALL send an event when it starts indexing each volume and another when that volume is done. Options that walk no folder and are not deep SHALL scan while the index builds instead of waiting for it.

#### Scenario: Not elevated
- **WHEN** the volumes cannot be read (an unelevated process)
- **THEN** the scan walks every folder and reports no issue for it

#### Scenario: Options that walk nothing start at once
- **GIVEN** an option that only deletes files found by a glob, and an option that walks a folder on an indexed volume
- **WHEN** the scan runs
- **THEN** the glob option starts before the volume is indexed and the walk option starts after it
