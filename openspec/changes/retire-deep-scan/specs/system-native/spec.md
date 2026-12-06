## REMOVED Requirements

### Requirement: Expert mode gates expert-only sources
**Reason**: Expert mode is removed with the deep scan, its only tenant (spike §5b). Risky options rely on risk tags, safe defaults and hold-to-confirm.
**Migration**: `cleaning.expert` is ignored when loading and rejected by `settings set`. The deep scan's developer options are in the Projects source; `Thumbs.db`, `.DS_Store` and Office crash temporaries are in *Leftover files*.

## ADDED Requirements

### Requirement: Deep searches cover the user profile
The app and the command line SHALL pass the user profile folder as the deep-search root of every scan. No setting SHALL turn deep searches off; leaving a deep option off leaves it out of the scan.

#### Scenario: Default dry run
- **WHEN** `flushr flush --dry-run --cleaner leftovers` runs
- **THEN** the leftover patterns are searched under the user profile and the report is printed

#### Scenario: Retired deep scan
- **WHEN** `flushr flush --dry-run --cleaner deepscan` runs
- **THEN** it exits with code 2 and names `deepscan` as an unknown cleaner
