## MODIFIED Requirements

### Requirement: Measurement per option
Each scanned option SHALL report its ordered items, the number of files and the reclaimable bytes. Only files removed by `delete` actions SHALL count toward reclaimable bytes, using their logical size. When the NTFS index lists a file with several hard links, the option SHALL count its bytes once, and only when all its links are among the option's items; otherwise the file counts 0 bytes. Without the index, files count their logical size. Items of other supported commands SHALL be listed with zero reclaimable bytes. Options with unsupported commands SHALL be reported as unsupported.

#### Scenario: Delete action
- **GIVEN** `walk.files` on a folder with files of 10 and 20 bytes
- **WHEN** the option is scanned
- **THEN** it reports 2 files and 30 reclaimable bytes

#### Scenario: Vacuum action
- **WHEN** an option's only action is `sqlite.vacuum` on an existing 4096-byte database
- **THEN** the database is listed and the option reports 0 reclaimable bytes

#### Scenario: Hard links all in the option
- **GIVEN** the index lists `store\a` and `store\b`, two links of one 100-byte file, and nothing else links it
- **WHEN** an option deleting `store` is scanned
- **THEN** it reports 2 files and 100 reclaimable bytes

#### Scenario: A project still links the file
- **GIVEN** the index lists `store\a`, a 100-byte file also linked from `project\node_modules\a`
- **WHEN** an option deleting `store` is scanned
- **THEN** `store\a` is listed and the option reports 0 reclaimable bytes
