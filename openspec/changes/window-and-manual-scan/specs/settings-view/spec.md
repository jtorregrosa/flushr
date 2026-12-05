## MODIFIED Requirements

### Requirement: Changes that affect the catalog rescan
Changing *Custom locations* or *Community cleaners* SHALL rebuild the sources and, when a scan has already run, start a scan so the Clean view lists the new sources. Before the first scan it SHALL NOT start one; it SHALL re-run the presence check instead. Changing other settings SHALL NOT start a scan.

#### Scenario: Custom location added
- **WHEN** the owner adds a folder to *Custom locations* after a scan
- **THEN** a *Custom* source is listed after the rescan, off by default

#### Scenario: Not scanned yet
- **WHEN** the owner adds a folder before any scan
- **THEN** no scan starts
