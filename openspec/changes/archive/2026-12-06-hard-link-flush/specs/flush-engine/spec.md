## MODIFIED Requirements

### Requirement: Files and folders are removed safely
Files SHALL be deleted permanently, clearing the read-only attribute when needed. Folders SHALL be removed only when empty; a folder that still has contents SHALL be skipped as not empty. Freed bytes SHALL be measured from the file at deletion time. A file with several hard links SHALL count as freed only when its last link is deleted, once, also when its links are deleted in parallel.

#### Scenario: Read-only file
- **WHEN** a planned file has the read-only attribute
- **THEN** it is deleted and its size is counted as freed

#### Scenario: Folder with unplanned content
- **WHEN** a planned folder still contains a file the plan did not list
- **THEN** the folder and that file are kept and the folder is skipped as not empty

#### Scenario: Hard links deleted together
- **GIVEN** `store\a` and `store\b` are two links of one 40-byte file, and nothing else links it
- **WHEN** both are deleted, in parallel
- **THEN** 40 bytes are counted as freed, once

#### Scenario: A project keeps a link
- **GIVEN** `store\a` is a 100-byte file also linked from `project\a`
- **WHEN** `store\a` is deleted
- **THEN** 0 bytes are counted as freed and `project\a` keeps its content

### Requirement: Dry run uses the same plan
A dry run SHALL execute the same plan with the same checks and SHALL report what would be freed, deleted, skipped and refused, without changing the file system or the registry. A file with several hard links SHALL count, in a dry run, what the plan's estimate gives it.

#### Scenario: Preview
- **WHEN** a plan is executed as a dry run
- **THEN** every planned file still exists afterwards and the reported bytes equal the bytes of the files that passed the checks
