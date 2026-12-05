# Spec Delta

## MODIFIED Requirements

### Requirement: Commands not yet available are skipped
Items whose operation is a modify command flushr does not implement SHALL be skipped as not available yet, without touching them. Implemented modify commands are `sqlite.vacuum`, `cookie`, the app-data commands (`json`, `ini`, `office_registrymodifications`, `chrome.*`, `mozilla.*`) and the native commands. Native items SHALL be skipped as not available when no native operations are supplied.

#### Scenario: Cookie command
- **WHEN** a selected option plans an item with the `cookie` command
- **THEN** the item is not skipped as not available; it follows the keep-list rules

#### Scenario: JSON command
- **WHEN** a selected option plans an item with the `json` command
- **THEN** the item is not skipped as not available; it follows the app-data editing rules

#### Scenario: Unknown modify command
- **WHEN** a plan contains an item whose modify command flushr does not implement
- **THEN** the item is skipped as not available and the file is unchanged

#### Scenario: Native command without operations
- **WHEN** a selected option plans a `flushr.clipboard` item and no native operations are supplied
- **THEN** the item is skipped as not available
