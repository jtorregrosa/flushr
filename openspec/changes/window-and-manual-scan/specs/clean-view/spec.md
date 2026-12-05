## MODIFIED Requirements

### Requirement: The app scans on its own and reports progress
The app SHALL start a scan only when the owner asks for one, and on its own only after a real flush and after a Settings change that rebuilds the sources once a scan has run; it SHALL NOT scan when the window opens. Scans SHALL run on a background thread. While scanning, it SHALL emit progress with options finished, options total, files and bytes found so far, and the view SHALL be in the Scanning state; when the scan ends it SHALL emit the new view. A second scan request while scanning SHALL be ignored; a cancel request SHALL stop the scan and keep the previous results.

#### Scenario: No scan at startup
- **WHEN** the app starts
- **THEN** no scan runs, the view is in the Idle state, and a presence check that stops at the first item of each source lists the installed apps without measuring them

#### Scenario: Progress then result
- **WHEN** a scan of 10 options runs
- **THEN** progress events report increasing finished counts up to 10 and a final view event carries the results with state Ready

#### Scenario: Cancelled scan
- **WHEN** the owner cancels a scan that has finished 4 of 10 options
- **THEN** the view returns to the results of the previous scan, or to the Idle state when there were none

### Requirement: Layout states
The Clean view SHALL show the Idle state before any scan (the installed sources listed with their toggles and unknown sizes `—`, hero `0 B` in secondary text with *NOT SCANNED*, a sentence inviting a scan, a Scan button in the receipt, Flush hidden, status Ready), the Scanning state while a scan runs with no previous results (hero counting up, rows appearing as sources finish, Flush disabled, status Busy), the Empty state when nothing is selected or nothing was found (total `0 B`, an explanatory sentence, Flush disabled, status Ready), and the Ready state otherwise (Flush enabled showing the selected total).

#### Scenario: Not scanned
- **WHEN** the app opens
- **THEN** the hero reads *NOT SCANNED*, every installed source is listed with its toggle and size `—`, the receipt offers *Scan*, and pressing it starts a scan

#### Scenario: Nothing found
- **WHEN** the scan finishes without any item
- **THEN** the hero shows `0 B`, the sentence says there is nothing to flush, and the Flush button is disabled

#### Scenario: Ready
- **WHEN** 9.47 GiB is selected
- **THEN** the hero shows `9.47` with unit `GiB` and the Flush button reads `Flush 9.47 GiB`

### Requirement: Rows expand inline one at a time
Clicking a source row anywhere but its toggle, activating its chevron or pressing Enter on a focused row SHALL expand its options below it; doing it again SHALL collapse them, and expanding another row SHALL collapse the first. Only a click on the row's toggle (or Space on the focused row) SHALL switch the source. Clicking an option line SHALL still switch the option, since it has nothing to expand. Option lines SHALL always show their risk tag; a source row SHALL show the risk tag of its most severe selected option only.

#### Scenario: Click expands
- **WHEN** the owner clicks the Chrome row name
- **THEN** Chrome's options are shown and the Chrome row stays on

#### Scenario: Click on the toggle switches
- **WHEN** the owner clicks the Chrome row toggle
- **THEN** the Chrome row switches off and its options stay collapsed

#### Scenario: One open row
- **WHEN** Chrome is expanded and the owner expands Firefox
- **THEN** Firefox's options are shown and Chrome's are hidden

#### Scenario: Row risk tag
- **WHEN** Chrome `cookies` (SIGNS OUT, caution) is selected
- **THEN** the Chrome row shows `SIGNS OUT`; when it is deselected the tag disappears from the row but stays on the option line
