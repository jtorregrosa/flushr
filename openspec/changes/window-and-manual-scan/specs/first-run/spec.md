## MODIFIED Requirements

### Requirement: The first run asks three questions beside the running scan
Until the first run is done, the Clean view SHALL replace the source list with three questions: the browser used most, keeping the owner signed in, and showing expert options. The questions SHALL NOT start a scan; when the owner starts one, its progress SHALL stay visible in the hero and the status bar. The questions SHALL appear again only if `general.first_run_done` is false.

#### Scenario: First launch
- **WHEN** flushr starts with `general.first_run_done` false
- **THEN** the Clean view shows the three questions and no scan runs

#### Scenario: Already done
- **WHEN** `general.first_run_done` is true
- **THEN** the Clean view shows the source list and no questions

### Requirement: The browser question offers the browsers the scan found
The browser question SHALL list the browser sources found by the last scan or, before any scan, by the presence check. Until the presence check answers it SHALL read *Detecting browsers…* and offer no choice.

#### Scenario: Browsers found
- **WHEN** the scan finishes and finds Chrome and Firefox
- **THEN** the question offers Chrome and Firefox

#### Scenario: Not scanned yet
- **WHEN** no scan has run
- **THEN** the question offers the installed browsers found by the presence check
