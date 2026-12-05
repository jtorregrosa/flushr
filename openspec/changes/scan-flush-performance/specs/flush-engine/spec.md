## ADDED Requirements

### Requirement: Items of an option run in parallel
A flush SHALL delete the files and links of one option in parallel. Edit and row-cleaner items SHALL run one at a time in plan order, after the deletions planned before them. Folders SHALL be removed after every other item of the option, deepest first; folders of the same depth MAY be removed in parallel. Re-validation, link, protection and cancellation checks SHALL apply to every item as before, and the option's result SHALL list skipped and failed items in plan order.

#### Scenario: Large cache
- **WHEN** an option plans 20,000 files in 4,000 folders
- **THEN** every file and folder is removed, the folders after their contents, and the result counts 24,000 deleted

#### Scenario: Folder with unplanned content
- **WHEN** a planned folder still contains a file the plan did not list
- **THEN** the folder is skipped as not empty, whatever order its planned files were removed in
