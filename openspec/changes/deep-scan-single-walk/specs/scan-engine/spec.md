## MODIFIED Requirements

### Requirement: Deep search only over chosen roots
`search="deep"` actions SHALL walk only the root folders the caller supplies for that scan, applying the action's filters. With no roots supplied they SHALL yield nothing. A scan SHALL walk each root once, however many deep actions it runs, and every deep action SHALL filter that one listing. Results SHALL keep rule order. The presence check SHALL count a cleaner with a deep action as present without walking.

#### Scenario: Default scan
- **WHEN** a scan runs without deep-scan roots
- **THEN** options whose actions are all deep yield no items

#### Scenario: Root supplied
- **GIVEN** root `D:\Work` containing `x\Thumbs.db`
- **WHEN** a deep action with `regex="^Thumbs\.db$"` is scanned with that root
- **THEN** it yields `D:\Work\x\Thumbs.db`

#### Scenario: One walk for many deep actions
- **GIVEN** two deep options (`.tmp` and `.bak`) and one walk option between them
- **WHEN** they are scanned with one root
- **THEN** the root is listed once, each deep option yields its own files, and the report lists the options in rule order

#### Scenario: Present before a scan
- **WHEN** the presence check meets a cleaner whose option has a deep action
- **THEN** the cleaner counts as present and nothing is walked
