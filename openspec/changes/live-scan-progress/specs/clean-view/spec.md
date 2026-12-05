## MODIFIED Requirements

### Requirement: The app scans on its own and reports progress
The app SHALL start a scan only when the owner asks for one, and on its own only after a real flush and after a Settings change that rebuilds the sources once a scan has run; it SHALL NOT scan when the window opens. Scans SHALL run on a background thread. While scanning, it SHALL emit progress with options finished, options total, files and bytes found so far (including the partial counts of options still running), the source and option being read, the hero sentence and the status line, at most one event every 80 ms and a last one when the scan goes quiet; the view SHALL be in the Scanning state and SHALL draw each progress event as it arrives (hero figure, progress bar, options label, sentence, status bar and a busy dot on the row being read). When the scan ends it SHALL emit the new view. A second scan request while scanning SHALL be ignored; a cancel request SHALL stop the scan and keep the previous results.

#### Scenario: No scan at startup
- **WHEN** the app starts
- **THEN** no scan runs, the view is in the Idle state, and a presence check that stops at the first item of each source lists the installed apps without measuring them

#### Scenario: Progress then result
- **WHEN** a scan of 10 options runs
- **THEN** progress events report increasing finished counts up to 10 and a final view event carries the results with state Ready

#### Scenario: Where the scan is
- **WHEN** the scan is reading the Cache option of Google Chrome and has found 3,208 files
- **THEN** the hero sentence reads *Reading Google Chrome · Cache — 3,208 files so far.* and the Google Chrome row shows the busy dot

#### Scenario: Live figures
- **WHEN** a progress event arrives with 1.2 GiB found
- **THEN** the hero figure reads 1.2 GiB without waiting for the scan to end

#### Scenario: Cancelled scan
- **WHEN** the owner cancels a scan that has finished 4 of 10 options
- **THEN** the view returns to the results of the previous scan, or to the Idle state when there were none
