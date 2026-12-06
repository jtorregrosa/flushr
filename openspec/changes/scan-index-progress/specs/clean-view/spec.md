## ADDED Requirements

### Requirement: Progress names the volume being indexed
While a scan indexes a volume and no option is being read, the hero sentence SHALL read *Indexing C: so folders read faster…* (with that volume's drive). While a volume is indexed, the status line SHALL start with *Scanning · indexing C:*, followed by the option and file counts.

#### Scenario: Indexing before the first walk
- **WHEN** the scan is indexing `C:` and every option that started has finished
- **THEN** the hero sentence reads *Indexing C: so folders read faster…* and the status line reads *Scanning · indexing C: · 4 of 20 options · 312 files*
