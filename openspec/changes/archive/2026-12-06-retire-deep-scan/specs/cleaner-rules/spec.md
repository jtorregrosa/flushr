## MODIFIED Requirements

### Requirement: Shipped rules load cleanly
The rule set compiled into a release SHALL load with zero rejected rules, and the loaded rule set SHALL be stable across builds from the same sources. The shipped rule set SHALL consist of the vendored BleachBit CleanerML corpus, except the files flushr retires, plus the CleanerML files authored by flushr, which MUST be kept in a separate folder that the corpus sync script never modifies. A retired file SHALL stay vendored unchanged and SHALL NOT be embedded.

#### Scenario: Release build
- **WHEN** the embedded rules are loaded in a test build
- **THEN** the rejection report is empty and the cleaner and option ids match the recorded snapshot

#### Scenario: flushr-authored System cleaner
- **WHEN** the embedded rules are loaded
- **THEN** cleaner `system` with label `System` is present with options `tmp`, `windows_tmp`, `logs`, `memory_dump`, `prefetch`, `muicache`, `recycle_bin`, `dns_cache`, `clipboard` and `updates`

#### Scenario: Corpus sync keeps authored rules
- **WHEN** the vendored corpus is re-synced with `scripts/sync-cleaners.ps1`
- **THEN** the flushr-authored rule files are unchanged

#### Scenario: Deep scan retired
- **WHEN** the embedded rules are loaded
- **THEN** `deepscan.xml` is still in the vendored folder, no cleaner `deepscan` is loaded, and cleaner `leftovers` with label `Leftover files` is present with options `thumbs_db`, `ds_store` and `office_tmp`
