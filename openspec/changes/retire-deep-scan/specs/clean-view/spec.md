## REMOVED Requirements

### Requirement: Deep options that are off are not scanned
**Reason**: Its scenarios describe the retired Deep scan source and Expert mode.
**Migration**: Replaced by "Deep sources that are off are not scanned", the same rule shown with *Leftover files*.

## ADDED Requirements

### Requirement: Deep sources that are off are not scanned
A scan SHALL leave out every option with a deep search that the remembered selections leave off (its source off, or the option off). After that scan such an option SHALL show an unknown size, its source SHALL stay listed with `· not scanned` after its detail text, and a flush SHALL ignore it. The next scan with the option on SHALL measure it.

#### Scenario: Leftover files on by default
- **WHEN** the owner scans with the default selections
- **THEN** the three Leftover files options are measured with the rest

#### Scenario: Leftover files off
- **WHEN** the owner turns *Leftover files* off and scans
- **THEN** the profile is not walked, the *Leftover files* row ends with `· not scanned` and shows an unknown size, and the other sources show their results

#### Scenario: Turned on after the scan
- **WHEN** the owner turns *Leftover files* on after that scan
- **THEN** its size stays unknown until the next scan, which measures it
